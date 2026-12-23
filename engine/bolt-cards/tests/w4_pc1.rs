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
    // Dread Tiller: [needs:zone-cast] ready once merged: lane asl. "put a land card from your hand or graveyard onto the battlefield tapped"
    // Seraph of the Sword: [needs:other] ready once merged: lane dmgmod. "Prevent all combat damage that would be dealt to this creature"
    // Launch Mishap: [needs:other] ready once merged: lane p11. "Counter target creature or planeswalker spell"
    // Pia Nalaar, Chief Mechanic: [needs:token=nalaar_aetherjet] ready once merged: lane tokens. "an X/X colorless Vehicle artifact token named Nalaar Aetherjet"
    // Ant-Man, Elusive Avenger: [needs:other] ready once merged: lane restrict. "can't be blocked by creatures with greater power"
    // Batroc the Leaper: [needs:count] ready once merged: lane targets. "each of up to X targets, where X is the number of times he was kicked"
    // Everett K. Ross, Hapless Attaché: [needs:other] ready once merged: lane p5. "Commander creatures you control get +1/+1 and have lifelink"
    // Vision, Synthezoid Avenger: [needs:other] ready once merged: lane trek. "Vision phases out": no effect here phases out the source itself
    // Parked (the lane building the piece in brackets, where one is):
    // Together Forever: [needs:other] "When that creature dies this turn, return that card": the delayed trigger doesn't carry which creature died; "target creature with a counter on it" is lane p11's (lane delay)
    // Tamiyo's Logbook: [needs:cost] "costs {1} less to activate for each other artifact you control": lane D's artifact count can't leave out the source (lane reduce)
    // Yuna's Decision: [needs:zone-cast] "you may put a creature card and/or a land card from your hand onto the battlefield" (lane J has it) (lane zonecast2)
    // Linvala, the Preserver: [needs:branch] "if an opponent has more life than you", "if an opponent controls more creatures than you" as trigger conditions (lane cond)
    // Obsessive Skinner: [needs:branch] "if there are four or more card types among cards in your graveyard" as a trigger condition (lane cond)
    // Baxter Building: [needs:cost] "Activate only if you control a creature with toughness 4 or greater" (lane cond)
    // Reaper's Scythe: [needs:count] "for each player who lost life this turn" (lane count2)
    // Captain Marvel, Apex Avenger: [needs:counters] "Whenever you put one or more counters on another creature ... the same number and kind of counters" (lane counters2)
    // Fleecemane Lion: [needs:counters] "Monstrosity 1" (only monstrosity X exists), "As long as this creature is monstrous" (lane counters2)
    // Stormbreath Dragon: [needs:counters][needs:count] "Monstrosity 3" (only monstrosity X exists), "damage to each opponent equal to the number of cards in that player's hand" (lane counters2)
    // Human Torch: [needs:other] "until end of turn, whenever he deals combat damage to an opponent, he deals that much damage to each other opponent" (lane delay)
    // The Thing: [needs:counters] "double the number of each kind of counter on any number of target permanents you control" (lane counters2)
    // Kang Prime: [needs:zone-cast] "exile cards from the top of your library until you exile a nonland card. Put two time counters on that card. If it doesn't have suspend, it gains suspend" (lane suspend)
    // Okoye, Mighty and Adored: [needs:other] "Whenever that creature attacks the monarch this turn" (lane delay)
    // Photon, Mighty Marvel: [needs:other] "add that much mana of any one color. Until end of turn, you don't lose this mana"
    // Progenitor's Icon: [needs:choice] "The next spell of the chosen type you cast this turn can be cast as though it had flash" (lane zonecast2)
    // Puppet Master, String Puller: [needs:other] "Whenever one or more goaded creatures deal combat damage to one of your opponents"
    // Silver Surfer, Galactus's Herald: [needs:other] "until the end of your next turn, target creature attacks that player each combat if able" (lane restrict2)
    // Stilt-Man, Towering Terror: [needs:other] "gain control of target noncreature, nonland permanent that player controls until the end of your next turn" (lane control)
    // Ultimate Nullification: [needs:cost][needs:other] "sacrifice a legendary creature" as an additional cost, "Put Ultimate Nullification on the bottom of its owner's library" (lane castcost)
    // West Coast Expansion: [needs:zone-cast] "If X is 5 or more, you may cast a Hero spell from your hand without paying its mana cost" (lane zonecast2)
    // Haunting Voyage: [needs:choice][needs:branch] "Choose a creature type. Return up to two creature cards of that type", "If this spell was foretold" (lane cond)
    // Exploration Broodship: [needs:zone-cast] "cast a permanent spell from your graveyard by sacrificing a land in addition to paying its other costs" (lane zonecast2)
    // Astrologian's Planisphere: [needs:keyword-trigger] "whenever you draw your third card each turn", granted to the equipped creature
    // Blue Mage's Cane: [needs:copy] "exile up to one target instant or sorcery card ... copy it. You may cast the copy by paying {3}" (lane zonecast2)
    // Krile Baldesion: [needs:other] "target creature card with mana value equal to that spell's mana value"
    // Professor Hojo: [needs:cost] "The first activated ability you activate during your turn that targets a creature you control costs {2} less" (lane reduce)
    // Summon: Esper Valigarmanda: [needs:zone-cast] "Exile an instant or sorcery card from each graveyard", "You may cast an instant or sorcery card exiled with this Saga" (lane zonecast2)
    // Summon: Valefor: [needs:choice] "Each opponent chooses a creature with the greatest mana value among creatures they control" (lane group)
    // Betor, Ancestor's Voice: [needs:count] "equal to the amount of life you gained this turn", "mana value less than or equal to the amount of life you lost this turn" (lane count2)
    // Colfenor's Urn: [needs:other] "if three or more cards have been exiled with this artifact, sacrifice it. If you do, return those cards"
    // Glorybringer: [needs:keyword-trigger] "You may exert this creature as it attacks. When you do" (lane acttrig)
    // Legion Warboss: [needs:other] "That token gains haste until end of turn and attacks this combat if able" (lane restrict2)
    // Lord of the Forsaken: [needs:other] "Spend this mana only to cast a spell from your graveyard"
    // Necropolis Fiend: [needs:cost] "Exile X cards from your graveyard" as a cost, the player choosing the cards (lane castcost)
    // Neriv, Crackling Vanguard: [needs:count][needs:zone-cast] "the number of differently named tokens you control", "During any turn you attacked with a commander, you may play those cards" (lane zonecast2)
    // Rampart Architect: [needs:token=wall_1_3_white_defender][needs:other] "Whenever a creature you control with defender dies" (the token is on core-w4-tokens) (lane dietrig)
    // Sidar Kondo of Jamuraa: [needs:keyword-trigger][needs:other] "Flanking", "Creatures your opponents control without flying or reach can't block creatures with power 2 or less" (lane restrict2)
    // Tempt with Vengeance: [needs:token=elemental_1_1_red_haste][needs:multiplayer] "Each opponent may create X 1/1 red Elemental creature tokens with haste": an accepted offer makes a fixed number of tokens only (the token is on core-w4-tokens)
    // Tip the Scales: [needs:count] "all creatures get -X/-X until end of turn, where X is the sacrificed creature's toughness" (lane count2)
    // Voracious Bibliophile: [needs:count] "Whenever you cast a spell with one or more targets, draw that many cards" (lane casttrig)
    // Wakestone Gargoyle: [needs:other] "Creatures you control with defender can attack this turn as though they didn't have defender" (lane restrict2)
    // Walking Bulwark: [needs:other] "can attack as though it didn't have defender, and assigns combat damage equal to its toughness" for a target, until end of turn (lane restrict2)
    // Peema Aether-Seer: [needs:other] "Target creature blocks this turn if able"; the {E} equal to the greatest power is lane A's (lane restrict2)
    // Graaz, Unstoppable Juggernaut: [needs:other] "Juggernauts you control attack each combat if able", "Other creatures you control have base power and toughness 5/3 and are Juggernauts" (lane scope)
    // Serra Avenger: [needs:other] "You can't cast Serra Avenger during your first, second, or third turns of the game"
    // Tangleweave Armor: [needs:count] "Equipped creature gets +X/+X, where X is the greatest mana value among your commanders" (lane count2)
    // Experimental Lab // Staff Room: [needs:other] "manifest dread, then put two +1/+1 counters and a trample counter on that creature"; the pool text has no Staff Room half
    // One with the Multiverse: [needs:zone-cast] "Once during each of your turns, you may cast a spell from your hand or the top of your library without paying its mana cost" (lane zonecast2)
    // Skola Grovedancer: [needs:other] "Whenever a land card is put into your graveyard from anywhere": the engine's trigger fires once for several lands at a time (lane dietrig)
    // Bast, Panther Goddess: [needs:other] "can't attack or block unless you control three or more creatures"
    // Black Bolt, Inhuman King: [needs:keyword-trigger] "becomes the target of a spell or ability an opponent controls, destroy target nonland permanent that player controls": the trigger doesn't say which player
    // Captain America, Living Legend: [needs:keyword-trigger] "Whenever a creature you control becomes tapped during your turn, if it's the first time that creature has become tapped this turn"
    // First Family: [needs:count] "the number of colors among permanents you control and spells you've cast this turn": lane A counts the permanents only
    // Hawkeye, Avenging Archer: [needs:keyword-trigger] "Whenever a creature an opponent controls dies, if Hawkeye dealt damage to it this turn": the trigger counts your creatures too
    // Heart-Shaped Herb: [needs:other] "prevent 1 of that damage", "You may sacrifice a creature. If you do, return that card to the battlefield"
    // Heroic Sacrifice: [needs:other] "all damage that would be dealt to you and creatures you control is dealt to the chosen creature instead", "put its counters on"
    // Kang Dynasty: [needs:multiplayer][needs:other] "Until your next turn, whenever any of those creatures deals combat damage to a player, draw a card"
    // Killmonger, Ruthless Usurper: [needs:choice] "that player sacrifices an artifact of their choice" (only a nontoken artifact exists)
    // Lady Loki, Agent of Chaos: [needs:keyword-trigger][needs:count] "your first instant, sorcery, or Villain spell each turn", "the difference between that spell's mana value and that nonland card's mana value"
    // Lockjaw, Slobbering Teleporter: [needs:branch] "put a +1/+1 counter on Lockjaw. When you do": whether the counter was put isn't known, so it would trigger with Lockjaw gone
    // Love on the Battlefield: [needs:keyword-trigger] "Whenever you attack with exactly two creatures, those creatures"
    // M'Baku, Jabari Chieftain: [needs:branch][needs:keyword-trigger] "if there is no monarch", "Whenever a creature attacks one of your opponents, if that player is the monarch"
    // Molecule Man: [needs:zone-cast] "Nonland cards in your hand have miracle {0}"
    // Nakia, Wakandan Operative: [needs:keyword-trigger] "Whenever your commander enters" (only enters or attacks exists)
    // Namor, Atlantean King: [needs:token=merfolk_1_1_blue][needs:keyword-trigger] "Whenever Namor attacks a player who has more life than you, other creatures you control attacking that player" (the token is on core-w4-tokens)
    // Palace Jailer: [needs:other] "exile target creature an opponent controls until an opponent becomes the monarch"
    // Power Pack: [needs:zone-cast] "exile target instant or sorcery card from your graveyard chosen at random. At the beginning of your next upkeep, you may cast that card without paying its mana cost"
    // Queen Mother Ramonda: [needs:other] "As long as you're the monarch, creatures with power 2 or less can't attack you"
    // Rescue, Pepper Potts: [needs:branch] "If it was an artifact, put a +1/+1 counter on Rescue": no branch on a target being an artifact
    // She-Hulk, Wallbreaker: [needs:keyword-trigger] "Whenever a Hero you control becomes blocked, put a +1/+1 counter on that Hero for each creature blocking it"
    // Shuri's Fabricator: [needs:counters] "Return target artifact card from your graveyard to the battlefield with a finality counter on it"
    // Speed, Young Avenger: [needs:other] "can't be blocked this turn except by creatures with haste"
    // Storm, Queen of Wakanda: [needs:keyword-trigger] "Whenever a creature with flying attacks you" (the trigger here also counts attacks on your planeswalkers)
    // Superior Foes of Spider-Man: [needs:zone-cast] "you may play that card until you exile another card with this creature"
    // T'Chaka, Venerable King: [needs:choice] "you may put an artifact or land card from among the milled cards into your hand"
    // T'Challa, the Black Panther: [needs:keyword-trigger] "Whenever you cast an artifact spell with mana value 4 or greater"
    // The Fantasticar: [needs:keyword-trigger][needs:token=construct_4_4_flying_haste] "Whenever you cast your fourth noncreature spell each turn"
    // The Spear of Bashenga: [needs:branch][needs:keyword-trigger] "if there is no monarch", "Whenever equipped creature attacks the monarch"
    // Titan of Littjara: [needs:count] "draw a card for each other creature you control that shares a creature type with it"
    // W'Kabi, Shield of the Nation: [needs:token=rhino_4_4_green_trample][needs:keyword-trigger] "Whenever you attack with your commander, if you control an artifact with mana value 4 or greater"
    // Wakanda Forever!: [needs:counters][needs:choice] lane put: "You may put a permanent card from among them onto the battlefield with an indestructible counter on it. You may put a permanent card from among them into your hand"
    // Willie Lumpkin, Postman: [needs:multiplayer][needs:choice] "that player may draw a card. If they do, that player can't attack you or permanents you control during their next turn"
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

/// The offered crew activation of `v`.
fn crew(g: &mut Game, v: ObjId) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Activate(x, n) | Action::ActivateWith(x, n, _) => {
                x == v && g.def_of(v).activated[n].crew > 0
            }
            _ => false,
        })
        .expect("crew");
    act(g, a);
    settle(g);
}

/// Seat 0 attacks seat `q` with `attackers` (no blocks), to the second main phase.
fn swing(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let attack = if g.n_players() == 2 {
            Action::Attack(a)
        } else {
            Action::AttackPlayer(a, q)
        };
        act(g, attack);
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Names each of `want` that's offered, says yes, then finishes choosing with `No` where that's legal.
fn wants(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .chain([Action::Yes, Action::No])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

// ---- Casey Jones, Back Alley Brute ----

#[test]
fn casey_jones_counters_an_attacker_and_hits_any_opponent() {
    let mut g = multi(4);
    let casey = put(&mut g, 0, "Casey Jones, Back Alley Brute");
    let bears = put(&mut g, 0, "Grizzly Bears");
    swing(
        &mut g,
        &[casey, bears],
        1,
        wants(vec![at(bears), Target::Player(2)]),
    );
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(
        life(&g),
        vec![40, 40 - 4 - 3, 39, 40],
        "one counter, 1 damage to seat 2"
    );
}

// ---- The Scorpion God ----

#[test]
fn the_scorpion_god_draws_for_minus_counters_and_comes_back() {
    let mut g = game2();
    let god = put(&mut g, 0, "The Scorpion God");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(god, 0));
    assert!(!object_targets(&g).contains(&god), "another creature");
    let n = library(&g, 0);
    run(&mut g, pick(vec![at(elves)]));
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    assert_eq!(library(&g, 0), n - 1, "it died with a -1/-1 counter");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![at(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(library(&g, 0), n - 1, "no counter, no card");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![at(god)]));
    assert_eq!(g.obj(god).zone, Zone::Graveyard);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(god).zone, Zone::Hand, "back at the end step");
}

// ---- Adaptive Training Post ----

#[test]
fn adaptive_training_post_stores_three_and_copies_the_next_spell() {
    let mut g = game2();
    let post = put(&mut g, 0, "Adaptive Training Post");
    let bolt = |g: &mut Game| {
        let b = hand(g, 0, "Lightning Bolt");
        cast_with(g, b, pick(vec![Target::Player(1)]));
    };
    for n in [1, 2, 3, 3] {
        assert_eq!(
            g.legal_actions().contains(&Action::Activate(post, 0)),
            g.obj(post).kind_counters == 3
        );
        bolt(&mut g);
        assert_eq!(g.obj(post).kind_counters, n, "at most three");
    }
    assert_eq!(life(&g)[1], 28);
    act(&mut g, Action::Activate(post, 0));
    settle(&mut g);
    assert_eq!(g.obj(post).kind_counters, 0);
    bolt(&mut g);
    assert_eq!(life(&g)[1], 22, "the Bolt and its copy");
    assert_eq!(g.obj(post).kind_counters, 1, "a copy isn't cast");
}

// ---- Peema Trailblazer ----

#[test]
fn peema_trailblazer_gets_energy_and_exhausts_it() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Peema Trailblazer");
    swing(&mut g, &[p], 2, first);
    assert_eq!((life(&g)[2], g.players[0].energy), (37, 3));
    assert!(!g.legal_actions().contains(&Action::Activate(p, 0)));
    g.players[0].energy = 12;
    let n = library(&g, 0);
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!((g.power(p), g.players[0].energy), (5, 6));
    assert_eq!(library(&g, 0), n - 5, "counters first, then the cards");
    assert!(!g.legal_actions().contains(&Action::Activate(p, 0)), "only once");
}

// ---- The Falcon, Airship Restored ----

#[test]
fn the_falcon_may_be_sacrificed_to_reanimate_and_returns_itself() {
    for sacrificed in [true, false] {
        let mut g = multi(4);
        let falcon = put(&mut g, 0, "The Falcon, Airship Restored");
        put(&mut g, 0, "Grizzly Bears");
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let theirs = graveyard(&mut g, 2, "Serra Angel");
        crew(&mut g, falcon);
        swing(&mut g, &[falcon], 2, |g| {
            assert!(!object_targets(g).contains(&theirs) && !object_targets(g).contains(&falcon));
            if sacrificed {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(life(&g), vec![40, 40, 36, 40]);
        let (f, a) = if sacrificed {
            (Zone::Graveyard, Zone::Battlefield)
        } else {
            (Zone::Battlefield, Zone::Graveyard)
        };
        assert_eq!((g.obj(falcon).zone, g.obj(angel).zone), (f, a));
        assert_eq!(
            g.legal_actions().contains(&Action::Activate(falcon, 0)),
            sacrificed
        );
        if sacrificed {
            act(&mut g, Action::Activate(falcon, 0));
            settle(&mut g);
            assert_eq!(g.obj(falcon).zone, Zone::Battlefield);
            assert!(g.obj(falcon).tapped);
        }
    }
}

// ---- King Solomon's Frogs ----

#[test]
fn king_solomons_frogs_exiles_one_per_opponent_and_the_controllers_draw() {
    let mut g = multi(4);
    let one = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let stolen = put(&mut g, 3, "Serra Angel");
    g.objects[stolen.0 as usize].controller = 2; // seat 3's, under seat 2's control
    let left = put(&mut g, 3, "Serra Angel");
    let mine = put(&mut g, 0, "Serra Angel");
    let frogs = hand(&mut g, 0, "King Solomon's Frogs");
    let before: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    let mut choose = wants(vec![at(one), at(stolen)]);
    cast_with(&mut g, frogs, |g| {
        let offered = object_targets(g);
        assert!(!offered.contains(&bears) && !offered.contains(&mine));
        choose(g)
    });
    assert_eq!((g.obj(one).zone, g.obj(stolen).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(g.obj(left).zone, Zone::Battlefield, "up to one");
    let drawn: Vec<usize> = (0..4).map(|p| before[p] - library(&g, p)).collect();
    assert_eq!(drawn, vec![0, 1, 1, 0], "its controller, not its owner");
    act(&mut g, Action::Activate(frogs, 0));
    assert_eq!(g.obj(frogs).zone, Zone::Exile);
    settle(&mut g);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
}

// ---- Aethersquall Ancient ----

#[test]
fn aethersquall_ancient_returns_every_other_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "Aethersquall Ancient");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let stone = put(&mut g, 1, "Mind Stone");
    assert!(!g.legal_actions().contains(&Action::Activate(a, 0)));
    g.players[0].energy = 8;
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!((g.obj(bears).zone, g.obj(angel).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(
        (g.obj(a).zone, g.obj(stone).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[0].energy, 0, "your upkeep only");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].energy, 3);
}

// ---- Star Athlete ----

#[test]
fn star_athlete_makes_the_controller_sacrifice_or_take_five() {
    for sacrificed in [true, false] {
        let mut g = multi(4);
        let athlete = put(&mut g, 0, "Star Athlete");
        let stone = put(&mut g, 2, "Mind Stone");
        let mut asked = None;
        swing(&mut g, &[athlete], 1, |g| {
            if let Pending::Decide(q) = g.pending {
                asked = Some(q);
                return if sacrificed {
                    yes_or_first(g)
                } else {
                    no_or_first(g)
                };
            }
            let offered = object_targets(g);
            assert!(offered.iter().all(|&x| !g.types_of(x).land), "nonland");
            assert!(g.legal_actions().contains(&Action::No), "up to one");
            Action::Target(at(stone))
        });
        assert_eq!(asked, Some(2), "its controller chooses");
        let (zone, left) = if sacrificed {
            (Zone::Graveyard, 40)
        } else {
            (Zone::Battlefield, 35)
        };
        assert_eq!(g.obj(stone).zone, zone);
        assert_eq!(life(&g), vec![40, 37, left, 40]);
    }
}

#[test]
fn star_athlete_blitzed_has_haste_and_draws_as_it_dies() {
    let mut g = game2();
    let athlete = hand(&mut g, 0, "Star Athlete");
    act(&mut g, Action::CastAlternative(athlete));
    settle(&mut g);
    assert!(g.keywords(athlete).has(Keywords::HASTE));
    let n = library(&g, 0);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(athlete).zone, Zone::Graveyard);
    assert_eq!(library(&g, 0), n - 1);
}

// ---- Franklin Richards, Ascendant ----

#[test]
fn franklin_richards_discovers_after_a_noncreature_spell() {
    for cast in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Franklin Richards, Ascendant");
        let elves = top(&mut g, 0, "Llanowar Elves");
        if cast {
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
            advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
            assert_eq!(g.obj(elves).zone, Zone::Exile);
            act(&mut g, Action::Cast(elves));
            settle(&mut g);
            assert_eq!(g.obj(elves).zone, Zone::Battlefield);
        } else {
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
            assert_eq!(g.obj(elves).zone, Zone::Library);
        }
    }
}

// ---- H.E.R.B.I.E., Lovable Robot ----

#[test]
fn herbie_surveils_after_a_noncreature_spell() {
    for cast in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "H.E.R.B.I.E., Lovable Robot");
        top(&mut g, 0, "Llanowar Elves");
        if cast {
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
        }
        let mut asked = false;
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            let a = if g.decision.is_some() {
                asked = true;
                first(&g)
            } else {
                Action::PassPriority
            };
            act(&mut g, a);
        }
        assert_eq!(asked, cast);
    }
}

#[test]
fn herbie_turns_one_mana_into_any_color() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    let h = put(&mut g, 0, "H.E.R.B.I.E., Lovable Robot");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let turn = g.turn;
    g.objects[h.0 as usize].since_turn = turn;
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "summoning sick"
    );
    g.objects[h.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(h, 0));
    act(&mut g, Action::Mode(3)); // red
    assert!(g.obj(h).tapped);
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37);
}

// ---- Shuri, the Black Panther ----

#[test]
fn shuri_counts_three_then_six_artifacts() {
    for artifacts in [2, 3, 5, 6] {
        let mut g = game2();
        let shuri = put(&mut g, 0, "Shuri, the Black Panther");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        for _ in 0..artifacts {
            put(&mut g, 0, "Mind Stone");
        }
        put(&mut g, 1, "Mind Stone");
        let n = library(&g, 0);
        swing(&mut g, &[shuri], 1, first);
        assert_eq!(
            library(&g, 0),
            n - usize::from(artifacts >= 3),
            "{artifacts} artifacts"
        );
        let p = if artifacts >= 6 { 4 } else { 2 };
        assert_eq!((g.power(shuri), g.power(bears), g.power(theirs)), (p, p, 2));
    }
}

// ---- War Machine, Avenging Arsenal ----

#[test]
fn war_machine_gives_attacking_modified_creatures_double_strike() {
    let mut g = game2();
    let war = put(&mut g, 0, "War Machine, Avenging Arsenal");
    let grown = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    for x in [grown, home] {
        g.objects[x.0 as usize].counters = 1;
    }
    swing(&mut g, &[war, grown, plain], 1, first);
    assert!(g.keywords(grown).has(Keywords::DOUBLE_STRIKE));
    for x in [war, plain, home] {
        assert!(!g.keywords(x).has(Keywords::DOUBLE_STRIKE));
    }
    assert_eq!(life(&g)[1], 40 - 3 - 2 * 3 - 2);
}

// ---- Dragon Man, Reformed Robot ----

#[test]
fn dragon_man_measures_noncreatures_and_is_cast_from_the_graveyard() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Dragon Man, Reformed Robot");
    assert_eq!(
        (g.power(dragon), g.toughness(dragon)),
        (0, 5),
        "lands have mana value 0"
    );
    put(&mut g, 0, "Gigantosaurus");
    graveyard(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 1, "Gilded Lotus");
    assert_eq!(g.power(dragon), 0, "creatures and others' permanents don't count");
    put(&mut g, 0, "Mind Stone");
    assert_eq!(g.power(dragon), 2);
    graveyard(&mut g, 0, "Extract Power");
    assert_eq!(g.power(dragon), 6);

    let mut g = game2();
    let dragon = graveyard(&mut g, 0, "Dragon Man, Reformed Robot");
    let way = |g: &Game| {
        g.legal_actions().into_iter().find(
            |a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == dragon && k >= bolt_core::W3CE_WAY),
        )
    };
    assert_eq!(way(&g), None, "no card to discard");
    let kept = hand(&mut g, 0, "Forest");
    let gone = hand(&mut g, 0, "Mind Stone");
    let a = way(&g).expect("from the graveyard");
    act(&mut g, a);
    act(&mut g, Action::Pick(gone));
    act(&mut g, Action::Cast(dragon));
    settle(&mut g);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(
        (g.obj(kept).zone, g.obj(gone).zone),
        (Zone::Hand, Zone::Graveyard)
    );
}

// ---- Extract Power ----

#[test]
fn extract_power_plays_each_players_top_card_free_while_exiled() {
    let mut g = multi(4);
    let names = ["Grizzly Bears", "Colossal Dreadmaw", "Serra Angel", "Forest"];
    let tops: Vec<ObjId> = (0..4).map(|p| top(&mut g, p, names[p])).collect();
    let spell = hand(&mut g, 0, "Extract Power");
    cast_with(&mut g, spell, first);
    for &c in &tops {
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(g.hidden_face_down(1).iter().any(|e| e.0 == c), "face down");
        assert!(!g.hidden_face_down(0).iter().any(|e| e.0 == c), "you looked");
    }
    let mine: Vec<ObjId> = g.permanents(0).collect();
    for x in mine {
        g.objects[x.0 as usize].tapped = true;
    }
    act(&mut g, Action::Cast(tops[2]));
    settle(&mut g);
    assert_eq!(g.obj(tops[2]).zone, Zone::Battlefield);
    assert_eq!(g.obj(tops[2]).controller, 0, "free, and yours");
    // Still there on your next turn; nobody else may play them.
    turn_of(&mut g, 6, 3);
    assert!(!g.legal_actions().contains(&Action::PlayLand(tops[3])));
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::PlayLand(tops[3]));
    assert_eq!(g.obj(tops[3]).zone, Zone::Battlefield);
    assert!(g.legal_actions().contains(&Action::Cast(tops[1])));
}
