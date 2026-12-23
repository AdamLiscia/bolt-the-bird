//! Cards push 3, Standard lane S9. Scripts in src/scripts/w3_s9.rs. Helpers copied from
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

/// Casts `name` (added to player 0's hand) at `want`, and resolves everything.
fn cast_at(g: &mut Game, name: &str, want: Vec<Target>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, pick(want));
    c
}

/// Casts mode `m` of `name` (added to player 0's hand) at `want`, and resolves everything.
fn cast_mode(g: &mut Game, name: &str, m: u8, want: Vec<Target>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastModal(c, m));
    run(g, pick(want));
    c
}

/// Whether `a` is legal now.
fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the next declare attackers step and attacks with `who`; attack triggers wait on the
/// stack.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Finishes combat unblocked.
fn after_combat(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// Plays on (nobody attacks) to the first main phase of turn `turn`, cleanup steps included.
fn play_to_turn(g: &mut Game, turn: u32) {
    advance(g, |g| {
        g.turn == turn
            && g.step == Step::Main1
            && g.items.is_empty()
            && matches!(g.pending, Pending::Priority(_))
    });
}

/// A four-seat game, attacks chosen per opponent.
fn four() -> Game {
    multi(4)
}

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(p)) => Some(p),
            _ => None,
        })
        .collect()
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn every_lane_w3_s9_card_is_supported() {
    // Parked, one line per card in list order.
    // Unwelcome Sprite: [needs:choice] needs surveil order choice
    // Nameless Inversion: [needs:other] needs lose creature types until end of turn — the +3/-3 exists, nothing removes all creature types
    // Barbed Bloodletter: [needs:other] needs wither until end of turn — wither is only a printed flag, it can't be granted
    // Brambleback Brute: [needs:choice] needs choosing which counter to remove as a cost — the engine picks the kind for "Remove a counter from this creature"
    // Secret of Bloodbending: [needs:cost] needs waterbend — no waterbend spell cost; also no control of a player during one combat phase
    // Avatar Aang // Aang, Master of Elements: [needs:cost] needs waterbend — no "whenever you waterbend, earthbend, firebend, or airbend" trigger; also needs firebending
    // Spirit Water Revival: [needs:cost] needs waterbend — no optional waterbend spell cost
    // Foggy Swamp Visions: [needs:cost] needs waterbend — no waterbend {X} spell cost
    // Diligent Zookeeper: [needs:count] needs scale by creature types — nothing counts a creature's own types for a static
    // Benevolent River Spirit: [needs:cost] needs waterbend — no waterbend spell cost
    // Master Pakku: [needs:count] needs scale by Lesson cards in your graveyard — no "mill X, X the Lesson cards in your graveyard"
    // Buzzard-Wasp Colony: [needs:counters] needs a dead creature's counters put on the source — `PutDeadCountersOn` only takes a target slot, and its trigger includes the source's own death
    // Lo and Li, Twin Tutors: [needs:other] needs lifelink for spells you control — a static reaches permanents only, not Lesson spells
    // Combustion Man: [needs:branch] needs "unless its controller has it deal damage to them" — no Decision for the target's controller to take the damage instead
    // The Boulder, Ready to Rumble: [needs:count] needs earthbend X — earthbend takes a fixed number, not the creatures with power 4 or greater
    // Leaves from the Vine: [needs:count] needs "a creature or Lesson card in your graveyard" condition — only a creature-card count exists
    // Bitter Work: [needs:other] needs "whenever you attack a player with a creature with power 4 or greater" trigger — no attack trigger filtered by power
    // Hermitic Herbalist: [needs:cost] needs Lesson-only mana — mana can be limited to creature spells, not to Lesson spells
    // Uncle Iroh: [needs:other] needs firebending — no mana that lasts until end of combat
    // Razor Rings: [needs:count] needs life gain equal to excess damage — excess damage is only counted for tokens
    // Giant Koi: [needs:cost] needs waterbend — no waterbend activation cost
    // Watery Grasp: [needs:cost] needs waterbend — no waterbend activation cost; also no "its owner shuffles it into their library" for the enchanted creature
    // Foggy Swamp Hunters: [needs:count] needs "drawn two or more cards this turn" static condition — the count exists, no StaticCondition reads it
    // Messenger Hawk: [needs:count] needs "drawn two or more cards this turn" static condition — the count exists, no StaticCondition reads it
    // Spider-Verse: [needs:copy] needs a copy of a permanent spell you cast from outside your hand — no such trigger-and-copy, and the legend rule is off only for all your permanents, not for Spiders
    // Origin of Spider-Man: [needs:other] needs a permanent type change on a target ("becomes a legendary Spider Hero") — chapter II
    // Mysterio, Master of Illusion: [needs:token=3/3 blue Illusion Villain] needs new token: a 3/3 blue Illusion Villain creature token — also needs exiling those tokens when the source leaves
    // Electro, Assaulting Battery: [needs:cost] needs unspent red mana kept between steps — only green can be kept; also no "you may pay {X}. When you do" on leaving
    // Kraven the Hunter: [needs:other] needs "a creature with the greatest power among its controller's dies" trigger — no dies trigger compares power
    // Symbiote Spider-Man: [needs:other] needs giving a target this card's other abilities for good — Find New Host
    // Urban Retreat: [needs:cost] needs "return a tapped creature you control" as an activation cost — also no "put this card from your hand onto the battlefield"
    // Scorpion, Seething Striker: [needs:other] needs a target creature connives — only the source connives, or a target by a count
    // Superior Foes of Spider-Man: [needs:zone-cast] needs playable until you exile another card with the source — exiled cards are playable for fixed durations only
    // Wall Crawl: [needs:other] needs "can't be blocked by creatures with defender" — no evasion against a keyword
    // Thwip!: [needs:count] needs "if the target has a creature type" rider — no life gain gated by the target's subtype
    // Skyward Spider: [needs:branch] needs "as long as it's modified" static condition — modified is only a scope for your creatures
    // Weftwalking: [needs:cost] needs "the first spell each player casts during each of their turns may be cast free" — no such alternative cost
    // Adagia, Windswept Bastion: [needs:copy] needs a token copy "except it's legendary" — token copies can only drop legendary
    // The Seriema: [needs:other] needs a static on other tapped legendary creatures — the tapped scope has no legendary filter
    // Memorial Vault: [needs:zone-cast] needs "exile the top X cards, X one plus the sacrificed artifact's mana value" — no exile-to-play by a sacrificed card's mana value
    // Bioengineered Future: [needs:counters] needs "enters with an additional +1/+1 counter for each land that entered this turn" — no count of lands that entered under your control this turn
    // Pinnacle Emissary: [needs:token=1/1 colorless Drone artifact with flying and "This token can block only creatures with flying.] needs new token: a 1/1 colorless Drone artifact creature token with flying and "This token can block only creatures with flying."
    // Dawnstrike Vanguard: [needs:count] needs "if you control two or more tapped creatures" condition — no count of tapped creatures as a condition
    // Cerebral Download: [needs:choice] needs surveil order choice
    // Scrounge for Eternity: [needs:other] needs a creature-or-Spacecraft card target — graveyard filters can't join a card type and a subtype
    // Full Bore: [needs:branch] needs "if it was cast for its warp cost" rider — nothing checks how the target was cast
    // Roving Actuator: [needs:keyword-trigger] needs void — no "a nonland permanent left the battlefield or a spell was warped this turn" condition
    // Close Encounter: [needs:cost] needs "choose a creature you control or a warped creature card you own in exile" as an additional cost
    // Lashwhip Predator: [needs:cost] needs a cost reduction for "your opponents control three or more creatures" — no such Reduction
    // All-Fates Scroll: [needs:count] needs draw X by differently named lands — the count is only a condition
    // Starport Security: [needs:cost] needs a conditional activated-cost reduction — "costs {2} less if you control a creature with a +1/+1 counter on it"
    // Thaumaton Torpedo: [needs:cost] activated cost {3} less if you attacked with a Spacecraft this turn — no conditional activated-cost reduction
    // Terra, Magical Adept // Esper Terra: [needs:copy][needs:other] Esper Terra copies a target nonlegendary enchantment and adds lore counters to a Saga copy; Terra puts up to one milled enchantment card into your hand
    // Summon: Leviathan: [needs:other] "return each creature that isn't a Kraken, Leviathan, Merfolk, Octopus, or Serpent", and a turn-long attack trigger for those types
    // Summon: Primal Odin: [needs:other] a creature gaining "whenever this creature deals combat damage to a player, that player loses the game"
    // Vaan, Street Thief: [needs:zone-cast][needs:branch] cast the exiled card or else create a Treasure; also a trigger on casting a spell you don't own
    // Balthier and Fran: [needs:other] a trigger on attacks by a Vehicle this creature crewed this turn
    // Serah Farron // Crystallized Serah: [needs:cost] the first legendary creature spell each turn costs {2} less
    // Lightning, Security Sergeant: [needs:zone-cast] playing an exiled card for as long as you control the source
    // Quistis Trepe: [needs:zone-cast] casting a target instant or sorcery card from any graveyard with mana of any type, then exiling it — the existing effects take permanent cards, or cast an opponent's card free
    for name in bolt_cards::scripts::W3_S9_SCRIPTED {
        supported(name);
    }
}

#[test]
fn giantfall_bites_or_destroys_an_artifact() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Giantfall");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), vec![mine], "your creature first");
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "it isn't a fight");
    let mut g = game2();
    let a = put(&mut g, 1, "Manalith");
    cast_mode(&mut g, "Giantfall", 1, vec![Target::Object(a)]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

#[test]
fn warren_torchmaster_blights_to_give_haste() {
    for yes in [true, false] {
        let mut g = game2();
        let t = put(&mut g, 0, "Warren Torchmaster");
        let b = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
        advance(&mut g, |g| !g.items.is_empty());
        run(&mut g, |g: &Game| {
            for a in [Action::Pick(t), Action::Target(Target::Object(b))] {
                if legal(g, a) && (yes || a != Action::Pick(t)) {
                    return a;
                }
            }
            no_or_first(g)
        });
        assert_eq!(g.keywords(b).has(Keywords::HASTE), yes);
        assert_eq!(g.power(t), if yes { 1 } else { 2 });
    }
}

#[test]
fn boggart_cursecrafter_pings_for_other_goblins_only() {
    let mut g = game2();
    put(&mut g, 0, "Boggart Cursecrafter");
    let gob = put(&mut g, 0, "Skirk Prospector");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Skirk Prospector");
    let before = life(&g)[1];
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(bear)]);
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(theirs)]);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(life(&g)[1], before);
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(gob)]);
    assert_eq!(life(&g)[1], before - 1);
    let mut g = four();
    put(&mut g, 0, "Boggart Cursecrafter");
    let gob = put(&mut g, 0, "Skirk Prospector");
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(gob)]);
    assert_eq!(life(&g), vec![40, 39, 39, 39], "each opponent");
}

#[test]
fn thoughtweft_lieutenant_pumps_for_itself_and_kithkin() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, "Thoughtweft Lieutenant", vec![Target::Object(b)]);
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    cast_at(&mut g, "Grizzly Bears", vec![Target::Object(b)]);
    assert_eq!(g.power(b), 3, "not a Kithkin");
    cast_at(&mut g, "Surly Farrier", vec![Target::Object(b)]);
    assert_eq!(g.power(b), 4);
}

#[test]
fn liminal_hold_exiles_until_it_leaves_and_gains_life() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g)[0];
    let c = cast_at(&mut g, "Liminal Hold", vec![Target::Object(b)]);
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(life(&g)[0], before + 2);
    cast_at(&mut g, "Disenchant", vec![Target::Object(c)]);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
    // No target: the life still comes.
    let mut g = game2();
    let before = life(&g)[0];
    cast_at(&mut g, "Liminal Hold", vec![]);
    assert_eq!(life(&g)[0], before + 2);
}

#[test]
fn glamermite_taps_or_untaps() {
    for m in 0..2u8 {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        g.objects[b.0 as usize].tapped = m == 1;
        let c = hand(&mut g, 0, "Glamermite");
        cast_with(&mut g, c, |g: &Game| {
            [Action::Mode(m), Action::Target(Target::Object(b))]
                .into_iter()
                .find(|&a| legal(g, a))
                .unwrap_or_else(|| first(g))
        });
        assert_eq!(g.obj(b).tapped, m == 0);
    }
}

#[test]
fn kulrath_zealot_exiles_to_play_and_landcycles() {
    let mut g = game2();
    let x = *g.players[0].library.last().unwrap();
    cast_at(&mut g, "Kulrath Zealot", vec![]);
    assert_eq!(g.obj(x).zone, Zone::Exile);
    assert!(legal(&g, Action::PlayLand(x)));
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 0);
    assert!(legal(&g, Action::PlayLand(x)), "until the end of your next turn");
    turn_of(&mut g, 6, 1);
    turn_of(&mut g, 7, 0);
    assert!(!legal(&g, Action::PlayLand(x)));
    let z = hand(&mut g, 0, "Kulrath Zealot");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(z, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(z).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "a basic land for the Zealot");
}

#[test]
fn surly_farrier_pumps_as_a_sorcery() {
    let mut g = game2();
    let f = put(&mut g, 0, "Surly Farrier");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(f, 0));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
    assert!(g.obj(f).tapped);
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    g.objects[f.0 as usize].tapped = false;
    assert!(!legal(&g, Action::Activate(f, 0)), "sorcery timing");
}

#[test]
fn mischievous_sneakling_is_every_creature_type_at_instant_speed() {
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let c = cast_at(&mut g, "Mischievous Sneakling", vec![]);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.has_subtype(c, "Goblin") && g.has_subtype(c, "Elf"));
}

#[test]
fn earth_kings_lieutenant_grows_allies_and_itself() {
    let mut g = game2();
    let ally = put(&mut g, 0, "Avatar Enthusiasts");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Zulaport Cutthroat");
    let c = cast_at(&mut g, "Earth King's Lieutenant", vec![]);
    assert!(counters(&g, ally) >= 1);
    assert_eq!(
        (counters(&g, bear), counters(&g, theirs), counters(&g, c)),
        (0, 0, 0)
    );
    cast_at(&mut g, "Zulaport Cutthroat", vec![]);
    assert_eq!(counters(&g, c), 1);
    cast_at(&mut g, "Grizzly Bears", vec![]);
    assert_eq!(counters(&g, c), 1, "not an Ally");
}

#[test]
fn sandbender_scavengers_grow_and_return_a_creature_within_their_power() {
    for yes in [true, false] {
        let mut g = game2();
        let sc = put(&mut g, 0, "Sandbender Scavengers");
        let seer = put(&mut g, 0, "Viscera Seer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let big = graveyard(&mut g, 0, "Serra Angel");
        act(&mut g, Action::ActivateWith(seer, 0, bear));
        settle(&mut g);
        assert_eq!(counters(&g, sc), 1);
        act(&mut g, Action::ActivateWith(seer, 0, sc));
        let mut offered = vec![];
        run(&mut g, |g: &Game| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = object_targets(g);
                return Action::Target(Target::Object(bear));
            }
            if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(g.obj(big).zone, Zone::Graveyard);
        if yes {
            assert_eq!(g.obj(sc).zone, Zone::Exile);
            assert_eq!(offered, vec![bear], "power 2: not the Angel");
            assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        } else {
            assert_eq!(g.obj(sc).zone, Zone::Graveyard);
            assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        }
    }
}

#[test]
fn aang_the_last_airbender_airbends_and_gains_lifelink_for_lessons() {
    let mut g = game2();
    let m = put(&mut g, 1, "Manalith");
    let c = hand(&mut g, 0, "Aang, the Last Airbender");
    let mut offered = vec![];
    cast_with(&mut g, c, |g: &Game| {
        offered = object_targets(g);
        Action::Target(Target::Object(m))
    });
    assert_eq!(offered, vec![m], "no lands, not Aang itself");
    assert_eq!(g.obj(m).zone, Zone::Exile);
    cast_at(&mut g, "Lightning Bolt", vec![Target::Player(1)]);
    assert!(!g.keywords(c).has(Keywords::LIFELINK), "not a Lesson");
    let l = hand(&mut g, 0, "Shared Roots");
    cast_with(&mut g, l, yes_or_first);
    assert!(g.keywords(c).has(Keywords::LIFELINK));
    play_to_turn(&mut g, 4);
    assert!(!g.keywords(c).has(Keywords::LIFELINK));
    let tapped = |g: &Game| g.permanents(1).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped(&g), 0);
    act(&mut g, Action::Cast(m));
    settle(&mut g);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert_eq!(tapped(&g), 2, "its owner casts it for {{2}}");
}

#[test]
fn glider_staff_airbends_a_creature_and_gives_flying() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = cast_at(&mut g, "Glider Staff", vec![Target::Object(theirs)]);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    assert_eq!(g.obj(c).attached_to, None);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn mai_jaded_edge_has_prowess_and_exhausts_once_for_double_strike() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mai, Jaded Edge");
    cast_at(&mut g, "Grizzly Bears", vec![]);
    assert_eq!(g.power(m), 1, "a creature spell");
    cast_at(&mut g, "Lightning Bolt", vec![Target::Player(1)]);
    assert_eq!((g.power(m), g.toughness(m)), (2, 4));
    assert!(!g.keywords(m).has(Keywords::DOUBLE_STRIKE));
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert!(!legal(&g, Action::Activate(m, 0)), "only once");
    turn_of(&mut g, 5, 0);
    assert!(g.keywords(m).has(Keywords::DOUBLE_STRIKE), "a counter lasts");
    assert!(!legal(&g, Action::Activate(m, 0)));
}

#[test]
fn avatar_enthusiasts_grow_for_allies() {
    let mut g = game2();
    let a = cast_at(&mut g, "Avatar Enthusiasts", vec![]);
    assert_eq!(counters(&g, a), 0, "another Ally");
    cast_at(&mut g, "Grizzly Bears", vec![]);
    assert_eq!(counters(&g, a), 0);
    cast_at(&mut g, "Avatar Enthusiasts", vec![]);
    assert_eq!(counters(&g, a), 1);
}

#[test]
fn cunning_maneuver_pumps_and_makes_a_clue() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, "Cunning Maneuver", vec![Target::Object(b)]);
    assert_eq!((g.power(b), g.toughness(b)), (5, 3));
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(clue[0], 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn treetop_freedom_fighters_bring_an_ally() {
    let mut g = game2();
    let a = put(&mut g, 0, "Avatar Enthusiasts");
    cast_at(&mut g, "Treetop Freedom Fighters", vec![]);
    let t = tokens(&g, 0, "Ally");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (1, 1));
    assert_eq!(g.colors_of(t[0]), [true, false, false, false, false]);
    assert_eq!(counters(&g, a), 2, "the Fighters and the token are both Allies");
}

#[test]
fn rocky_rebuke_is_one_sided() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Rocky Rebuke");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![mine]);
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

fn tapped_dual_draws(name: &str, colors: [bool; 5]) {
    let mut g = game2();
    let l = hand(&mut g, 0, name);
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    play_to_turn(&mut g, 5);
    g.manual_mana[0] = true;
    for c in 0..5u8 {
        assert_eq!(
            legal(&g, Action::TapForMana(l, c)),
            colors[c as usize],
            "color {c}"
        );
    }
    g.manual_mana[0] = false;
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn boiling_rock_prison_enters_tapped_and_cashes_in() {
    tapped_dual_draws("Boiling Rock Prison", [false, false, true, true, false]);
}

#[test]
fn sun_blessed_peak_enters_tapped_and_cashes_in() {
    tapped_dual_draws("Sun-Blessed Peak", [true, false, false, true, false]);
}

#[test]
fn sandman_counts_lands_evades_the_small_and_returns_with_a_land() {
    let mut g = game2();
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    let s = put(&mut g, 0, "Sandman, Shifting Scoundrel");
    assert_eq!((g.power(s), g.toughness(s)), (25, 25));
    attack(&mut g, &[s]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let blocks = |b: ObjId| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == b))
    };
    assert!(!blocks(small) && blocks(big));
    let mut g = game2();
    let s = graveyard(&mut g, 0, "Sandman, Shifting Scoundrel");
    assert!(
        !legal(&g, Action::Activate(s, 0)),
        "it needs a land card to target"
    );
    let l = graveyard(&mut g, 0, "Forest");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    assert!(!object_targets(&g).contains(&b));
    run(&mut g, pick(vec![Target::Object(l)]));
    assert!(g.obj(s).zone == Zone::Battlefield && g.obj(s).tapped);
    assert!(g.obj(l).zone == Zone::Battlefield && g.obj(l).tapped);
    assert_eq!(g.power(s), 26);
}

#[test]
fn flying_octobot_grows_once_each_turn_for_villains() {
    let mut g = game2();
    let o = cast_at(&mut g, "Flying Octobot", vec![]);
    cast_at(&mut g, "Grizzly Bears", vec![]);
    assert_eq!(counters(&g, o), 0);
    cast_at(&mut g, "Lurking Lizards", vec![]);
    assert_eq!(counters(&g, o), 1);
    cast_at(&mut g, "Lurking Lizards", vec![]);
    assert_eq!(counters(&g, o), 1, "once each turn");
    play_to_turn(&mut g, 5);
    cast_at(&mut g, "Lurking Lizards", vec![]);
    assert_eq!(counters(&g, o), 2);
}

#[test]
fn spider_suit_makes_a_spider_hero() {
    let mut g = game2();
    let s = put(&mut g, 0, "Spider-Suit");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    for t in ["Spider", "Hero", "Bear"] {
        assert!(g.has_subtype(b, t), "{t}");
    }
    assert!(!g.has_subtype(s, "Spider"));
}

#[test]
fn spider_man_no_more_leaves_a_1_1_defender_citizen() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    cast_at(&mut g, "Spider-Man No More", vec![Target::Object(a)]);
    assert_eq!((g.power(a), g.toughness(a)), (1, 1));
    let k = g.keywords(a);
    assert!(k.has(Keywords::DEFENDER) && !k.has(Keywords::FLYING) && !k.has(Keywords::VIGILANCE));
    assert!(g.has_subtype(a, "Citizen") && !g.has_subtype(a, "Angel"));
}

#[test]
fn swarm_has_mayhem_the_turn_it_was_discarded() {
    let mut g = game2();
    let old = graveyard(&mut g, 0, "Swarm, Being of Bees");
    let s = hand(&mut g, 0, "Swarm, Being of Bees");
    let gwen = put(&mut g, 0, "Spider-Gwen, Free Spirit");
    attack(&mut g, &[gwen]);
    run(&mut g, |g: &Game| {
        [Action::Discard(s), Action::Pick(s), Action::Yes]
            .into_iter()
            .find(|&a| legal(g, a))
            .unwrap_or_else(|| first(g))
    });
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert!(
        !legal(&g, Action::CastAlternative(old)),
        "not discarded this turn"
    );
    let a = Action::CastAlternative(s);
    assert!(legal(&g, a), "mayhem, with flash, during combat");
    let untapped = g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
    assert_eq!(
        g.permanents(0).filter(|&x| !g.obj(x).tapped).count(),
        untapped,
        "one land tapped, Swarm in"
    );
}

#[test]
fn spider_gwen_rummages_when_tapped() {
    for yes in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Spider-Gwen, Free Spirit");
        let c = hand(&mut g, 0, "Grizzly Bears");
        let h = hand_len(&g, 0);
        attack(&mut g, &[s]);
        run(&mut g, |g: &Game| {
            assert!(legal(g, Action::No), "you may");
            if yes {
                Action::Discard(c)
            } else {
                Action::No
            }
        });
        assert_eq!(hand_len(&g, 0), h);
        assert_eq!(g.obj(c).zone == Zone::Graveyard, yes);
    }
}

#[test]
fn lurking_lizards_grow_for_four_drops() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lurking Lizards");
    cast_at(&mut g, "Avatar Enthusiasts", vec![]);
    assert_eq!(counters(&g, l), 0, "mana value 3");
    cast_at(&mut g, "Liminal Hold", vec![]);
    assert_eq!(counters(&g, l), 1);
}

#[test]
fn steel_wrecking_ball_hits_a_creature_or_is_discarded() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let b = cast_at(&mut g, "Steel Wrecking Ball", vec![Target::Object(a)]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "Steel Wrecking Ball");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(object_targets(&g), vec![b]);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn reroute_systems_protects_or_hits_the_tapped() {
    let mut g = game2();
    let m = put(&mut g, 0, "Manalith");
    cast_mode(&mut g, "Reroute Systems", 0, vec![Target::Object(m)]);
    cast_at(&mut g, "Disenchant", vec![Target::Object(m)]);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    let untapped = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Reroute Systems");
    act(&mut g, Action::CastModal(c, 1));
    assert_eq!(object_targets(&g), vec![b]);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(untapped).zone, Zone::Battlefield);
}

#[test]
fn scour_for_scrap_finds_returns_or_both() {
    for m in 0..3u8 {
        let mut g = game2();
        let top = g.add_card(0, cid("Ornithopter"), Zone::Library);
        let old = graveyard(&mut g, 0, "Sol Ring");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Scour for Scrap");
        act(&mut g, Action::CastModal(c, m));
        assert!(!object_targets(&g).contains(&bear), "artifact cards only");
        run(&mut g, |g: &Game| {
            [Action::Target(Target::Object(old)), Action::Pick(top)]
                .into_iter()
                .find(|&a| legal(g, a))
                .unwrap_or_else(|| first(g))
        });
        assert_eq!(g.obj(top).zone == Zone::Hand, m != 1, "mode {m}");
        assert_eq!(g.obj(old).zone == Zone::Hand, m != 0, "mode {m}");
    }
}

#[test]
fn dubious_delicacy_shrinks_feeds_or_poisons() {
    let mut g = game2();
    let b = put(&mut g, 1, "Serra Angel");
    let c = cast_at(&mut g, "Dubious Delicacy", vec![Target::Object(b)]);
    assert_eq!((g.power(b), g.toughness(b)), (1, 1));
    assert!(g.has_subtype(c, "Food"));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 40]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let mut g = four();
    let c = put(&mut g, 0, "Dubious Delicacy");
    act(&mut g, Action::Activate(c, 1));
    assert_eq!(player_targets(&g), vec![1, 2, 3], "an opponent");
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn exosuit_savior_returns_another_permanent_of_yours() {
    let mut g = game2();
    let m = put(&mut g, 0, "Manalith");
    let theirs = put(&mut g, 1, "Manalith");
    let c = hand(&mut g, 0, "Exosuit Savior");
    let mut offered = vec![];
    cast_with(&mut g, c, |g: &Game| {
        offered = object_targets(g);
        assert!(legal(g, Action::No), "up to one");
        Action::Target(Target::Object(m))
    });
    assert!(!offered.contains(&c) && !offered.contains(&theirs));
    assert_eq!(g.obj(m).zone, Zone::Hand);
}

#[test]
fn illvoi_light_jammer_attaches_and_gives_hexproof_for_a_turn() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = cast_at(&mut g, "Illvoi Light Jammer", vec![Target::Object(b)]);
    assert_eq!((g.power(b), g.toughness(b)), (3, 4));
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
    play_to_turn(&mut g, 4);
    assert!(!g.keywords(b).has(Keywords::HEXPROOF));
    assert_eq!(g.toughness(b), 4);
    assert!(g.obj(c).attached_to.is_some());
}

#[test]
fn sinister_cryologist_shrinks_and_warps() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Sinister Cryologist");
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, pick(vec![Target::Object(a)]));
    assert_eq!((g.power(a), g.toughness(a)), (1, 4));
    assert_eq!(
        g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
        1,
        "warp {{U}}"
    );
    play_to_turn(&mut g, 4);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    play_to_turn(&mut g, 5);
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![Target::Object(a)]));
    play_to_turn(&mut g, 7);
    assert_eq!(
        g.obj(c).zone,
        Zone::Battlefield,
        "cast for its mana cost, it stays"
    );
}

#[test]
fn gravblade_heavy_wants_an_artifact() {
    let mut g = game2();
    let h = put(&mut g, 0, "Gravblade Heavy");
    put(&mut g, 1, "Manalith");
    assert_eq!(g.power(h), 3);
    assert!(!g.keywords(h).has(Keywords::DEATHTOUCH));
    put(&mut g, 0, "Manalith");
    assert_eq!((g.power(h), g.toughness(h)), (4, 4));
    assert!(g.keywords(h).has(Keywords::DEATHTOUCH));
}

#[test]
fn synthesizer_labship_animates_an_artifact_at_two_and_flies_at_nine() {
    let mut g = game2();
    let ship = put(&mut g, 0, "Synthesizer Labship");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let m = put(&mut g, 0, "Manalith");
    put(&mut g, 1, "Manalith");
    act(&mut g, Action::ActivateWith(ship, 0, bear));
    settle(&mut g);
    assert_eq!(g.objects[ship.0 as usize].kind_counters, 2);
    assert!(g.obj(bear).tapped && !g.types_of(ship).creature);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), vec![m], "another artifact you control");
    assert!(legal(&g, Action::No), "up to one");
    act(&mut g, Action::Target(Target::Object(m)));
    settle(&mut g);
    let t = g.types_of(m);
    assert!(t.creature && t.artifact);
    assert_eq!((g.power(m), g.toughness(m)), (2, 2));
    assert!(g.keywords(m).has(Keywords::FLYING));
    play_to_turn(&mut g, 4);
    assert!(!g.types_of(m).creature, "until end of turn");
    g.objects[ship.0 as usize].kind_counters = 8;
    assert!(!g.types_of(ship).creature);
    g.objects[ship.0 as usize].kind_counters = 9;
    let k = g.keywords(ship);
    assert!(g.types_of(ship).creature && k.has(Keywords::FLYING) && k.has(Keywords::VIGILANCE));
    // One charge counter: no trigger.
    let mut g = game2();
    let ship = put(&mut g, 0, "Synthesizer Labship");
    let m = put(&mut g, 0, "Manalith");
    g.objects[ship.0 as usize].kind_counters = 1;
    advance(&mut g, |g| {
        assert!(!matches!(g.pending, Pending::ChooseTarget(_)), "needs two");
        g.step == Step::Main2
    });
    assert!(!g.types_of(m).creature);
}

#[test]
fn virus_beetle_makes_each_opponent_discard() {
    let mut g = four();
    for p in 0..4 {
        hand(&mut g, p, "Grizzly Bears");
        hand(&mut g, p, "Serra Angel");
    }
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_at(&mut g, "Virus Beetle", vec![]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![n[0], n[1] - 1, n[2] - 1, n[3] - 1]);
}

#[test]
fn nebula_dragon_hits_any_target() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    cast_at(&mut g, "Nebula Dragon", vec![Target::Object(b)]);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    cast_at(&mut g, "Nebula Dragon", vec![Target::Player(1)]);
    assert_eq!(life(&g), vec![40, 37]);
}

#[test]
fn blooming_stinger_gives_another_creature_deathtouch() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 0, "Serra Angel");
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Blooming Stinger");
    let mut offered = vec![];
    cast_with(&mut g, c, |g: &Game| {
        offered = object_targets(g);
        Action::Target(Target::Object(b))
    });
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![b, a], "another, yours");
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH) && !g.keywords(a).has(Keywords::DEATHTOUCH));
    play_to_turn(&mut g, 4);
    assert!(!g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn meltstriders_gear_attaches_as_it_enters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 0, "Serra Angel");
    let c = cast_at(&mut g, "Meltstrider's Gear", vec![Target::Object(b)]);
    assert_eq!((g.power(b), g.toughness(b)), (4, 3));
    assert!(g.keywords(b).has(Keywords::REACH));
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(a)]));
    assert_eq!((g.power(a), g.power(b)), (6, 2));
}

#[test]
fn jidoor_is_a_tapped_land_or_mills_half_an_opponents_library() {
    for extra in [0, 1] {
        let mut g = four();
        let j = hand(&mut g, 0, "Jidoor, Aristocratic Capital // Overture");
        for _ in 0..extra {
            g.add_card(2, cid("Forest"), Zone::Library);
        }
        let before: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
        act(&mut g, Action::CastOmen(j));
        assert_eq!(player_targets(&g), vec![1, 2, 3]);
        run(&mut g, pick(vec![Target::Player(2)]));
        let after: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
        let half = before[2] - before[2] / 2;
        assert_eq!(after, vec![before[0], before[1], half, before[3]]);
        assert_eq!(g.obj(j).zone, Zone::Exile, "on an adventure");
        act(&mut g, Action::PlayLand(j));
        assert!(g.obj(j).zone == Zone::Battlefield && g.obj(j).tapped);
        g.manual_mana[0] = true;
        assert!(!legal(&g, Action::TapForMana(j, 1)));
        g.objects[j.0 as usize].tapped = false;
        assert!(legal(&g, Action::TapForMana(j, 1)));
    }
}

#[test]
fn battle_menu_offers_four_modes() {
    let mut g = game2();
    cast_mode(&mut g, "Battle Menu", 0, vec![]);
    let k = tokens(&g, 0, "Knight");
    assert_eq!(k.len(), 1);
    assert_eq!((g.power(k[0]), g.toughness(k[0])), (2, 2));
    assert_eq!(g.colors_of(k[0]), [true, false, false, false, false]);
    cast_mode(&mut g, "Battle Menu", 1, vec![Target::Object(k[0])]);
    assert_eq!((g.power(k[0]), g.toughness(k[0])), (2, 6));
    let a = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Battle Menu");
    act(&mut g, Action::CastModal(c, 2));
    assert_eq!(object_targets(&g), vec![a], "power 4 or greater");
    run(&mut g, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    // A fresh game: the first three casts used up the white mana.
    let mut g = game2();
    cast_mode(&mut g, "Battle Menu", 3, vec![]);
    assert_eq!(life(&g), vec![44, 40]);
}

#[test]
fn snow_villiers_counts_your_creatures() {
    let mut g = game2();
    let s = put(&mut g, 0, "Snow Villiers");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(s), g.toughness(s)), (1, 3));
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(s), g.toughness(s)), (2, 3));
}

#[test]
fn travel_the_overworld_is_cheaper_with_towns() {
    for towns in [0, 2] {
        let mut g = game2();
        for _ in 0..towns {
            put(&mut g, 0, "Midgar, City of Mako // Reactor Raid");
        }
        put(&mut g, 1, "Midgar, City of Mako // Reactor Raid");
        let h = hand_len(&g, 0);
        cast_at(&mut g, "Travel the Overworld", vec![]);
        assert_eq!(hand_len(&g, 0), h + 4);
        assert_eq!(g.permanents(0).filter(|&x| g.obj(x).tapped).count(), 7 - towns);
    }
}

#[test]
fn overkill_shrinks_toughness_only_for_the_turn() {
    let mut g = game2();
    let a = put(&mut g, 1, "Darksteel Colossus");
    assert!(g.keywords(a).has(Keywords::INDESTRUCTIBLE));
    let b = put(&mut g, 1, "Grizzly Bears");
    cast_at(&mut g, "Overkill", vec![Target::Object(a)]);
    assert!(
        g.obj(a).zone != Zone::Battlefield,
        "indestructible doesn't save it"
    );
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn choco_comet_deals_x_and_leaves_a_chocobo() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Choco-Comet");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 37]);
    let b = tokens(&g, 0, "Bird");
    assert_eq!(b.len(), 1);
    assert_eq!((g.power(b[0]), g.toughness(b[0])), (2, 2));
    assert!(!g.keywords(b[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(b[0]), [false, false, false, false, true]);
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!((g.power(b[0]), g.toughness(b[0])), (3, 2));
}

#[test]
fn sandworm_destroys_a_land_and_its_controller_may_fetch() {
    for take in [true, false] {
        let mut g = game2();
        let l = put(&mut g, 1, "Midgar, City of Mako // Reactor Raid");
        let fetched = g.add_card(1, cid("Forest"), Zone::Library);
        let c = hand(&mut g, 0, "Sandworm");
        let mut asked = false;
        cast_with(&mut g, c, |g: &Game| {
            let t = Action::Target(Target::Object(l));
            if legal(g, t) {
                return t;
            }
            assert_eq!(g.pending, Pending::Decide(1), "the land's controller decides");
            asked = true;
            [Action::Pick(fetched), Action::Yes]
                .into_iter()
                .find(|&a| take && legal(g, a))
                .unwrap_or(Action::No)
        });
        assert!(asked);
        assert_eq!(g.obj(l).zone, Zone::Graveyard);
        assert_eq!(g.obj(fetched).zone == Zone::Battlefield, take);
        assert_eq!(g.obj(fetched).tapped, take);
    }
}

fn is_citizen(g: &Game, x: ObjId) -> bool {
    (g.power(x), g.toughness(x)) == (1, 1)
        && g.def_of(x).colors == [true, false, false, false, true]
        && g.has_subtype(x, "Human")
        && g.has_subtype(x, "Citizen")
        && g.types_of(x).creature
}

#[test]
fn spider_girl_flies_on_your_turn_and_leaves_a_citizen() {
    for spell in ["Murder", "Unsummon"] {
        let mut g = game2();
        let c = put(&mut g, 0, "Spider-Girl, Legacy Hero");
        assert!(g.keywords(c).has(Keywords::FLYING));
        cast_at(&mut g, spell, vec![Target::Object(c)]);
        assert_ne!(g.obj(c).zone, Zone::Battlefield);
        let made = tokens(&g, 0, "Human Citizen");
        assert_eq!(made.len(), 1, "{spell}");
        assert!(is_citizen(&g, made[0]));
    }
    let mut g = game2();
    let c = put(&mut g, 0, "Spider-Girl, Legacy Hero");
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert!(!g.keywords(c).has(Keywords::FLYING), "your turn only");
}

#[test]
fn moogles_valor_counts_your_creatures_once_and_guards_them_all() {
    let mut g = game2();
    let mine = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Elves")];
    let theirs = put(&mut g, 1, "Grizzly Bears");
    cast_at(&mut g, "Moogles' Valor", vec![]);
    let m = tokens(&g, 0, "Moogle");
    assert_eq!(m.len(), 2, "one for each creature you had");
    for &x in &m {
        assert_eq!((g.power(x), g.toughness(x)), (1, 2));
        assert_eq!(g.def_of(x).colors, [true, false, false, false, false]);
        assert!(g.keywords(x).has(Keywords::LIFELINK) && g.has_subtype(x, "Moogle"));
        assert!(g.keywords(x).has(Keywords::INDESTRUCTIBLE), "the new ones too");
    }
    assert!(mine.iter().all(|&x| g.keywords(x).has(Keywords::INDESTRUCTIBLE)));
    assert!(!g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert!(
        !g.keywords(mine[0]).has(Keywords::INDESTRUCTIBLE),
        "until end of turn"
    );
    // No creatures: no Moogles.
    let mut g = game2();
    cast_at(&mut g, "Moogles' Valor", vec![]);
    assert!(tokens(&g, 0, "Moogle").is_empty());
}

#[test]
fn biomechan_engineer_brings_a_lander_then_draws_two_and_builds_a_robot() {
    let mut g = game2();
    let c = cast_at(&mut g, "Biomechan Engineer", vec![]);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
    assert!(tokens(&g, 0, "Robot").is_empty());
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0)); // not {T}: a new creature can
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    let r = tokens(&g, 0, "Robot");
    assert_eq!(r.len(), 1);
    assert_eq!((g.power(r[0]), g.toughness(r[0])), (2, 2));
    assert_eq!(g.def_of(r[0]).colors, [false; 5]);
    assert!(g.types_of(r[0]).artifact && g.types_of(r[0]).creature && !g.obj(r[0]).tapped);
}
