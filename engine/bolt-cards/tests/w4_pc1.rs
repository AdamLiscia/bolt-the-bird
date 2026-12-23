//! Cards push 4, lane PC1. Scripts in src/scripts/w4_pc1.rs. Helpers from handoff/push4/test_helpers.rs.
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

/// Puts `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

#[test]
fn every_lane_w4_pc1_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC1_SCRIPTED {
        supported(name);
    }
    // On the list, and supported without a script.
    for name in [
        "Indomitable Ancients",
        "Gigantosaurus",
        "Terrian, World Tyrant",
        "Zetalpa, Primal Dawn",
        "Dryad Arbor",
    ] {
        supported(name);
    }
    // Ready once a core branch is merged:
    // Avengers Quinjet: [needs:branch] ready once merged: lane asl. "You may put a Hero creature card from your hand onto the battlefield"
    // Casey Jones, Back Alley Brute: [needs:counters] ready once merged: lane H. "Whenever you put one or more +1/+1 counters on a creature you control"
    // Dread Tiller: [needs:counters] ready once merged: lanes H and asl. "Whenever a creature with a -1/-1 counter on it dies" (H), "put a land card from your hand or graveyard onto the battlefield tapped" (asl)
    // The Scorpion God: [needs:counters] ready once merged: lane H. "Whenever a creature with a -1/-1 counter on it dies"
    // Adaptive Training Post: [needs:counters] ready once merged: lane H. "if this artifact has fewer than three charge counters on it"
    // The Falcon, Airship Restored: [needs:branch] ready once merged: lane B. "you may sacrifice it. When you do": the sacrifice and whether it happened
    // Peema Trailblazer: [needs:count] ready once merged: lane A. "you get that many {E}"
    // Seraph of the Sword: [needs:other] ready once merged: lane dmgmod. "Prevent all combat damage that would be dealt to this creature"
    // Launch Mishap: [needs:other] ready once merged: lane p11. "Counter target creature or planeswalker spell"
    // Parked:
    // Together Forever: [needs:other] "When that creature dies this turn, return that card": the delayed trigger doesn't carry which creature died; "target creature with a counter on it" is lane p11's
    // Pia Nalaar, Chief Mechanic: [needs:token=vehicle_x_x_flying_crew_2_nalaar_aetherjet][needs:count] "create an X/X colorless Vehicle artifact token named Nalaar Aetherjet"; "pay one or more {E}" is lane H's
    // Tamiyo's Logbook: [needs:cost] "costs {1} less to activate for each other artifact you control": lane D's artifact count can't leave out the source
    // Yuna's Decision: [needs:zone-cast] "you may put a creature card and/or a land card from your hand onto the battlefield" (lane J has it)
    // Linvala, the Preserver: [needs:branch] "if an opponent has more life than you", "if an opponent controls more creatures than you" as trigger conditions
    // Obsessive Skinner: [needs:branch] "if there are four or more card types among cards in your graveyard" as a trigger condition
    // Baxter Building: [needs:cost] "Activate only if you control a creature with toughness 4 or greater"
    // Reaper's Scythe: [needs:count] "for each player who lost life this turn"
    // Captain Marvel, Apex Avenger: [needs:counters] "Whenever you put one or more counters on another creature ... the same number and kind of counters"
    // Fleecemane Lion: [needs:counters] "Monstrosity 1" (only monstrosity X exists), "As long as this creature is monstrous"
    // Stormbreath Dragon: [needs:counters][needs:count] "Monstrosity 3" (only monstrosity X exists), "damage to each opponent equal to the number of cards in that player's hand"
    // Human Torch: [needs:other] "until end of turn, whenever he deals combat damage to an opponent, he deals that much damage to each other opponent"
    // The Thing: [needs:counters] "double the number of each kind of counter on any number of target permanents you control"
    // Kang Prime: [needs:zone-cast] "exile cards from the top of your library until you exile a nonland card. Put two time counters on that card. If it doesn't have suspend, it gains suspend"
    // King Solomon's Frogs: [needs:count] "For each permanent exiled this way, its controller draws a card": after the exile the engine reads the owner
    // Okoye, Mighty and Adored: [needs:other] "Whenever that creature attacks the monarch this turn"
    // Photon, Mighty Marvel: [needs:other] "add that much mana of any one color. Until end of turn, you don't lose this mana"
    // Progenitor's Icon: [needs:choice] "The next spell of the chosen type you cast this turn can be cast as though it had flash"
    // Puppet Master, String Puller: [needs:other] "Whenever one or more goaded creatures deal combat damage to one of your opponents"
    // Silver Surfer, Galactus's Herald: [needs:other] "until the end of your next turn, target creature attacks that player each combat if able"
    // Stilt-Man, Towering Terror: [needs:other] "gain control of target noncreature, nonland permanent that player controls until the end of your next turn"
    // Ultimate Nullification: [needs:cost][needs:other] "sacrifice a legendary creature" as an additional cost, "Put Ultimate Nullification on the bottom of its owner's library"
    // West Coast Expansion: [needs:zone-cast] "If X is 5 or more, you may cast a Hero spell from your hand without paying its mana cost"
    // Haunting Voyage: [needs:choice][needs:branch] "Choose a creature type. Return up to two creature cards of that type", "If this spell was foretold"
    // Exploration Broodship: [needs:zone-cast] "cast a permanent spell from your graveyard by sacrificing a land in addition to paying its other costs"
    // Astrologian's Planisphere: [needs:keyword-trigger] "whenever you draw your third card each turn", granted to the equipped creature
    // Blue Mage's Cane: [needs:copy] "exile up to one target instant or sorcery card ... copy it. You may cast the copy by paying {3}"
    // Krile Baldesion: [needs:other] "target creature card with mana value equal to that spell's mana value"
    // Professor Hojo: [needs:cost] "The first activated ability you activate during your turn that targets a creature you control costs {2} less"
    // Summon: Esper Valigarmanda: [needs:zone-cast] "Exile an instant or sorcery card from each graveyard", "You may cast an instant or sorcery card exiled with this Saga"
    // Summon: Valefor: [needs:choice] "Each opponent chooses a creature with the greatest mana value among creatures they control"
    // Betor, Ancestor's Voice: [needs:count] "equal to the amount of life you gained this turn", "mana value less than or equal to the amount of life you lost this turn"
    // Colfenor's Urn: [needs:other] "if three or more cards have been exiled with this artifact, sacrifice it. If you do, return those cards"
    // Glorybringer: [needs:keyword-trigger] "You may exert this creature as it attacks. When you do"
    // Legion Warboss: [needs:other] "That token gains haste until end of turn and attacks this combat if able"
    // Lord of the Forsaken: [needs:other] "Spend this mana only to cast a spell from your graveyard"
    // Necropolis Fiend: [needs:cost] "Exile X cards from your graveyard" as a cost, the player choosing the cards
    // Neriv, Crackling Vanguard: [needs:count][needs:zone-cast] "the number of differently named tokens you control", "During any turn you attacked with a commander, you may play those cards"
    // Rampart Architect: [needs:token=wall_1_3_white_defender][needs:other] "a 1/3 white Wall creature token with defender", "Whenever a creature you control with defender dies"
    // Sidar Kondo of Jamuraa: [needs:keyword-trigger][needs:other] "Flanking", "Creatures your opponents control without flying or reach can't block creatures with power 2 or less"
    // Tempt with Vengeance: [needs:token=elemental_1_1_red_haste][needs:multiplayer] "Each opponent may create X 1/1 red Elemental creature tokens with haste": X tokens are only made for you
    // Tip the Scales: [needs:count] "all creatures get -X/-X until end of turn, where X is the sacrificed creature's toughness"
    // Voracious Bibliophile: [needs:count] "Whenever you cast a spell with one or more targets, draw that many cards"
    // Wakestone Gargoyle: [needs:other] "Creatures you control with defender can attack this turn as though they didn't have defender"
    // Walking Bulwark: [needs:other] "can attack as though it didn't have defender, and assigns combat damage equal to its toughness" for a target, until end of turn
    // Aethersquall Ancient: [needs:other] "Return all other creatures to their owners' hands"
    // Peema Aether-Seer: [needs:other] "Target creature blocks this turn if able"; the {E} equal to the greatest power is lane A's
    // Graaz, Unstoppable Juggernaut: [needs:other] "Juggernauts you control attack each combat if able", "Other creatures you control have base power and toughness 5/3 and are Juggernauts"
    // Serra Avenger: [needs:other] "You can't cast Serra Avenger during your first, second, or third turns of the game"
    // Tangleweave Armor: [needs:count] "Equipped creature gets +X/+X, where X is the greatest mana value among your commanders"
    // Experimental Lab // Staff Room: [needs:other] "manifest dread, then put two +1/+1 counters and a trample counter on that creature"; the pool text has no Staff Room half
    // One with the Multiverse: [needs:zone-cast] "Once during each of your turns, you may cast a spell from your hand or the top of your library without paying its mana cost"
    // Skola Grovedancer: [needs:other] "Whenever a land card is put into your graveyard from anywhere": the engine's trigger fires once for several lands at a time
    // Star Athlete: [needs:choice] "Its controller may sacrifice it. If they don't, this creature deals 5 damage to that player"
}

// ---- Helitrooper ----

#[test]
fn helitrooper_gives_another_attacker_flying() {
    let mut g = game2();
    let h = put(&mut g, 0, "Helitrooper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(h));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(object_targets(&g), vec![bears], "another attacking creature only");
    run(&mut g, pick(vec![at(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert!(!g.keywords(home).has(Keywords::FLYING) && !g.keywords(theirs).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(bears).has(Keywords::FLYING), "until end of turn");
}

#[test]
fn helitrooper_is_cheaper_to_equip() {
    let mut g = game_with(2, 0);
    let h = put(&mut g, 0, "Helitrooper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = put(&mut g, 0, "Bat'leth"); // Equip {2}, +2/+0
    act(&mut g, Action::Activate(e, 0));
    assert_eq!(object_targets(&g), vec![h], "{{2}} less: free, and only for it");
    run(&mut g, pick(vec![at(h)]));
    assert_eq!((g.power(h), g.power(bears)), (3, 2));
}

// ---- Shigeki, Jukai Visionary ----

#[test]
fn shigeki_returns_to_hand_and_puts_a_land_onto_the_battlefield_tapped() {
    let mut g = game2();
    let s = put(&mut g, 0, "Shigeki, Jukai Visionary");
    let under = top(&mut g, 0, "Mountain");
    let bears = top(&mut g, 0, "Grizzly Bears");
    let forest = top(&mut g, 0, "Forest");
    let tower = top(&mut g, 0, "Command Tower");
    let ring = top(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(s, 0));
    assert_eq!(g.obj(s).zone, Zone::Hand, "returned as a cost");
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LookPick { .. })));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(forest)) && legal.contains(&Action::Pick(tower)));
    for c in [bears, ring, under] {
        assert!(!legal.contains(&Action::Pick(c)), "a land card of the top four");
    }
    assert!(legal.contains(&Action::No), "you may");
    act(&mut g, Action::Pick(forest));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert!(g.obj(forest).tapped);
    for c in [bears, tower, ring] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(under).zone, Zone::Library);
}

#[test]
fn shigeki_channel_returns_x_nonlegendary_cards() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Shigeki, Jukai Visionary");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let legend = graveyard(&mut g, 0, "Bello, Bard of the Brambles");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    let before = untapped(&g);
    let channel = |x: u8| Action::ActivateX {
        id: s,
        n: 1,
        victim: None,
        x,
    };
    let legal = g.legal_actions();
    assert!(legal.contains(&channel(3)), "three nonlegendary cards");
    assert!(!legal.contains(&channel(4)), "no fourth target");
    act(&mut g, channel(2));
    let offered = object_targets(&g);
    for c in [bears, ring, bolt] {
        assert!(offered.contains(&c));
    }
    assert!(!offered.contains(&legend) && !offered.contains(&theirs));
    act(&mut g, Action::Target(at(bears)));
    assert!(!object_targets(&g).contains(&bears), "two different cards");
    act(&mut g, Action::Target(at(bolt)));
    assert_eq!(g.obj(s).zone, Zone::Graveyard, "discarded as a cost");
    assert_eq!(before - untapped(&g), 6, "{{X}}{{X}}{{G}}{{G}} with X = 2");
    settle(&mut g);
    assert_eq!((g.obj(bears).zone, g.obj(bolt).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(
        (g.obj(ring).zone, g.obj(legend).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}
