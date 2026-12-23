//! Cards push 4, lane PC12. Scripts in src/scripts/w4_pc12.rs. Helpers from handoff/push4/test_helpers.rs.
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

#[test]
fn every_lane_w4_pc12_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC12_SCRIPTED {
        supported(name);
    }
    // Ready once a core branch is merged:
    // Lychguard: ready once merged: lane mass. "Return all legendary creature cards from your graveyard to your hand"
    // Echoing Truth: ready once merged: lane mass. "all other permanents with the same name as that permanent"
    // Sporocyst: ready once merged: lane count2. "search your library for up to X basic land cards"
    // Shard of the Nightbringer: ready once merged: lane count2. "You gain life equal to the life lost this way"
    // Tomb Blade: ready once merged: lane p5. "that player loses life equal to the number of creatures they control unless they sacrifice a creature"
    // Lovestruck Beast // Heart's Desire: ready once merged: lane restrict. "This creature can't attack unless you control a 1/1 creature"
    // Battle Mammoth: ready once merged: lane p910. "Whenever a permanent you control becomes the target of a spell or ability an opponent controls"
    // Jenson Carthalion, Druid Exile: ready once merged: lane casttrig. "If that spell was all colors"
    // Ajani Unyielding: ready once merged: lane p4. "Put all nonland permanent cards revealed this way into your hand"
    // Parked, by missing piece:
    // Genestealer Locus: atktrig: "Whenever a creature attacks you"; and "attacks one of your opponents", planeswalkers left out
    // Triarch Stalker: atktrig: "Creatures attacking the last chosen player have menace"
    // Grazilaxx, Illithid Scholar: atktrig: "Whenever a creature you control becomes blocked, you may return it to its owner's hand"
    // Death Kiss: atktrig: "Whenever a creature an opponent controls attacks one of your opponents, double its power"; also "goad up to X target creatures" in a trigger
    // Loot Dispute: atktrig: "Whenever you attack the player who has the initiative"
    // Inquisitorial Rosette: atktrig: "creature token with vigilance that's attacking"; a token made attacking but untapped
    // Custodi Lich: monarch: "Whenever you become the monarch"
    // Archon of Coronation: monarch: "As long as you're the monarch, damage doesn't cause you to lose life"
    // Psychomancer: dietrig: "or is put into exile from the battlefield"
    // Shard of the Void Dragon: dietrig: "or is put into exile from the battlefield"
    // Kothophed, Soul Hoarder: dietrig: "Whenever a permanent owned by another player is put into a graveyard from the battlefield"
    // Caldaia Guardian: dietrig: "another creature you control with mana value 4 or greater dies"
    // Cryptic Pursuit: dietrig: "Whenever a face-down creature you control dies, exile it if it's an instant or sorcery card"; also manifest on "cast ... from your hand"
    // Lucius the Eternal: dietrig: "When that creature leaves the battlefield, return this card from exile"
    // Imotekh the Stormlord: dietrig: "Whenever one or more artifact cards leave your graveyard"
    // Genestealer Patriarch: counters2: "put an infection counter on target creature"; and "Whenever a creature with an infection counter on it dies"
    // Agent's Toolkit: counters2: "you may move a counter from this artifact onto that creature"; the player picks the kind
    // Aven Courier: counters2: "choose a counter on a permanent you control"
    // Bribe Taker: counters2: "for each kind of counter on permanents you control"
    // Contractual Safeguard: counters2: "Choose a kind of counter on a creature you control"
    // The War in Heaven: counters2: "with a necrodermis counter on it"; also "total mana value 8 or less"
    // Magus Lucea Kane: copy2: "or activate an ability with {X} in its activation cost this turn, copy that spell or ability"
    // Aboleth Spawn: copy2: "causes a triggered ability of that creature to trigger, you may copy that ability"
    // Mocking Doppelganger: copy2: "except it has "Other creatures with the same name as this creature are goaded.""
    // Psionic Ritual: copy2: "Replicate—Tap an untapped Horror you control"; also "copy it. You may cast the copy" for a graveyard card
    // Rowan Kenrith: copy2: "Target player gets an emblem with "Whenever you activate an ability that isn't a mana ability, copy it."; also "During target player's next turn"
    // Will Kenrith: copy2: "Target player gets an emblem with "Whenever you cast an instant or sorcery spell, copy it."; also "Until your next turn, instant, sorcery, and planeswalker spells that player casts cost {2} less"
    // Durnan of the Yawning Portal: zonecast2: "That spell has undaunted"
    // Primeval Spawn: zonecast2: "You may cast any number of spells with total mana value 10 or less from among them"; also "it wasn't cast or no mana was spent to cast it, exile it instead"
    // The Ruinous Powers: zonecast2: "When you cast a spell this way, its owner loses life equal to its mana value"
    // Tlincalli Hunter // Retrieve Prey: zonecast2: "you may pay {0} rather than pay the mana cost for a creature spell you cast from exile"
    // Vivien, Champion of the Wilds: zonecast2: "For as long as it remains exiled, you may cast it if it's a creature spell"; also "You may cast creature spells as though they had flash"
    // Fallaji Wayfarer: zonecast2: "Multicolored spells you cast have convoke"
    // Audacious Swap: zonecast2: "Otherwise, they may cast it without paying its mana cost"; the permanent's owner casts it
    // Sarevok's Tome: zonecast2: "If you have the initiative, add {C}{C} instead"; also "exile a nonland card. You may cast that card" with the dungeon condition
    // Izzet Chemister: zonecast2: "Cast any number of cards exiled with this creature without paying their mana costs"; the cost sacrifices it, and the ability then looks for cards exiled by the new object in the graveyard
    // Dusk Mangler: castcost: "sacrifice a creature, discard a card, or pay 4 life"; a three-way cost
    // Redemptor Dreadnought: castcost: "you may exile a creature card from your graveyard"; the card linked to the permanent
    // Necron Overlord: actcost2: "Tap X untapped artifacts you control"
    // Mortarion, Daemon Primarch: actcost2: "X can't be greater than the amount of life you lost this turn"; a cap on "you may pay {X}"
    // Valiant Changeling: reduce: "for each creature type among creatures you control"; at most {5}
    // Multiclass Baldric: cond: "As long as you have a full party, prevent all damage that would be dealt to equipped creature"
    // Rumor Gatherer: cond: "If this is the second time this ability has resolved this turn, draw a card instead"
    // Odric, Lunarch Marshal: cond: "creatures you control gain first strike until end of turn if a creature you control has first strike"; each keyword by itself, skulk too
    // Vexilus Praetor: scope: "Commanders you control have protection from everything"
    // Reaver Titan: scope: "Protection from mana value 3 or less"
    // Tyranid Prime: scope: "Other creatures you control have evolve"
    // Sludge Monster: scope: "Non-Horror creatures with slime counters on them lose all abilities and have base power and toughness 2/2"
    // Archelos, Lagoon Mystic: scope: "other permanents enter untapped"
    // Bess, Soul Nourisher: scope: "one or more other creatures you control with base power and toughness 1/1 enter"; the enters tests have no base power and toughness
    // Eight-and-a-Half-Tails: scope: "Target spell or permanent becomes white until end of turn"; the type lane changes permanents only, not a spell
    // Garna, the Bloodflame: group: "all creature cards in your graveyard that were put there from anywhere this turn"
    // Neyam Shai Murad: group: "that player chooses a permanent card in your graveyard"
    // Magus of the Balance: group: "then sacrifices the rest. Players discard cards and sacrifice creatures the same way"
    // Glorious Protector: hold: "you may exile any number of non-Angel creatures you control until this creature leaves the battlefield"
    // Inquisitor Eisenhorn: reveal: "You may reveal the first card you draw each turn as you draw it"; also the token Cherubael
    // Old One Eye: tokens: "create a 5/5 green Tyranid creature token"; also "At the beginning of your first main phase, you may discard two cards" from the graveyard
    // Goblin Spymaster: tokens: "creature token with "Creatures you control attack each combat if able.""
    // Wharf Infiltrator: tokens: "create a 3/2 colorless Eldrazi Horror creature token"
    // Squad Commander: tokens: "create a 1/1 white Kor Warrior creature token"; the full party condition is in lane cond
    // Nurgle's Conscription: other: "then exile that player's graveyard"; the owner isn't known once the card has moved
    // The Lost and the Damned: other: "Whenever a land you control enters from anywhere other than your hand"
    // Bell Borca, Spectral Sergeant: other: "Note the mana value of each card as it's put into exile"
    // Daxos of Meletis: other: "You gain life equal to that card's mana value"; for the card just exiled; the block limit is in lane restrict
}

/// Casts the sorcery `card` with this X at `target`, and resolves it.
fn cast_x_at(g: &mut Game, card: ObjId, x: u8, target: Target) {
    act(g, Action::CastX(card, x));
    run(g, pick(vec![target]));
}

fn zones(g: &Game, ids: &[ObjId]) -> Vec<Zone> {
    ids.iter().map(|&x| g.obj(x).zone).collect()
}

// ---- Thunderhawk Gunship ----

#[test]
fn thunderhawk_gunship_brings_two_warriors_and_lifts_your_attackers() {
    let mut g = multi(4);
    let ship = hand(&mut g, 0, "Thunderhawk Gunship");
    cast_with(&mut g, ship, first);
    let warriors = tokens(&g, 0, "Astartes Warrior");
    assert_eq!(warriors.len(), 2);
    for &w in &warriors {
        assert_eq!((g.power(w), g.toughness(w)), (2, 2));
        assert!(g.keywords(w).has(Keywords::VIGILANCE));
    }
    turn_of(&mut g, 7, 0);
    crew(&mut g, ship);
    // Put here after the crew was chosen, so it's untapped.
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Aegis Turtle");
    let before = life(&g);
    swing(&mut g, &[ship, bears], 2, first);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert!(!g.keywords(home).has(Keywords::FLYING), "it didn't attack");
    assert_eq!(life(&g)[2], before[2] - 8);
    turn_of(&mut g, 8, 1);
    assert!(!g.keywords(bears).has(Keywords::FLYING), "until end of turn");
}

// ---- New Horizons ----

#[test]
fn new_horizons_grows_your_creature_and_doubles_the_land() {
    let mut g = game_with(2, 0);
    let lands: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Forest")).collect();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "New Horizons");
    let mut answer = pick(vec![at(lands[0]), at(bears)]);
    cast_with(&mut g, c, |g| {
        assert!(!object_targets(g).contains(&theirs), "a creature you control");
        answer(g)
    });
    assert_eq!((g.obj(bears).counters, g.obj(theirs).counters), (1, 0));
    assert_eq!(g.obj(c).attached_to.map(|x| x.0), Some(lands[0]));
    g.objects[lands[0].0 as usize].tapped = false;
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            l[0]
        }
    });
    assert!(g.obj(lands[0]).tapped, "the land is tapped for it");
    let mystic = hand(&mut g, 0, "Elvish Mystic");
    assert!(
        !g.legal_actions().contains(&Action::Cast(mystic)),
        "both are blue"
    );
    for _ in 0..2 {
        let turtle = hand(&mut g, 0, "Aegis Turtle");
        cast_with(&mut g, turtle, first);
        assert_eq!(g.obj(turtle).zone, Zone::Battlefield);
    }
    let third = hand(&mut g, 0, "Aegis Turtle");
    assert!(!g.legal_actions().contains(&Action::Cast(third)), "two mana only");
}

// ---- Ashling the Pilgrim ----

#[test]
fn ashling_the_pilgrim_erupts_on_the_third_resolution() {
    let mut g = multi(4);
    let ashling = put(&mut g, 0, "Ashling the Pilgrim");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let turtle = put(&mut g, 3, "Aegis Turtle");
    for n in 1..=2 {
        act(&mut g, Action::Activate(ashling, 0));
        settle(&mut g);
        assert_eq!(g.obj(ashling).counters, n);
    }
    assert_eq!(life(&g), vec![40; 4]);
    act(&mut g, Action::Activate(ashling, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![37; 4], "three counters, each player");
    assert_eq!(
        zones(&g, &[ashling, bears, turtle]),
        vec![Zone::Graveyard, Zone::Graveyard, Zone::Battlefield],
        "a 1/1 again, dealt 3"
    );
    assert_eq!(g.obj(turtle).damage, 3);
}

#[test]
fn ashling_the_pilgrim_counts_resolutions_of_one_turn() {
    let mut g = multi(4);
    let ashling = put(&mut g, 0, "Ashling the Pilgrim");
    for _ in 0..2 {
        act(&mut g, Action::Activate(ashling, 0));
        settle(&mut g);
    }
    turn_of(&mut g, 7, 0);
    let before = life(&g);
    act(&mut g, Action::Activate(ashling, 0));
    settle(&mut g);
    assert_eq!(g.obj(ashling).counters, 3, "the first time this turn");
    assert_eq!(life(&g), before);
}

// ---- Lavalanche ----

#[test]
fn lavalanche_burns_a_player_and_their_creatures() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let turtle = put(&mut g, 2, "Aegis Turtle");
    let c = hand(&mut g, 0, "Lavalanche");
    cast_x_at(&mut g, c, 2, Target::Player(2));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(
        zones(&g, &bears),
        vec![
            Zone::Battlefield,
            Zone::Battlefield,
            Zone::Graveyard,
            Zone::Battlefield
        ]
    );
    assert_eq!(g.obj(turtle).damage, 2);
}

#[test]
fn lavalanche_burns_a_planeswalker_and_its_controllers_creatures() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let walker = put(&mut g, 3, "Garruk Wildspeaker");
    g.objects[walker.0 as usize].loyalty = 5;
    let c = hand(&mut g, 0, "Lavalanche");
    cast_x_at(&mut g, c, 2, at(walker));
    assert_eq!(g.obj(walker).loyalty, 3);
    assert_eq!(life(&g), vec![40; 4], "the player isn't dealt damage");
    assert_eq!(
        zones(&g, &bears),
        vec![
            Zone::Battlefield,
            Zone::Battlefield,
            Zone::Battlefield,
            Zone::Graveyard
        ]
    );
}

// ---- Burakos, Party Leader ----

#[test]
fn burakos_drains_the_defending_player_by_party() {
    let mut g = multi(4);
    let burakos = put(&mut g, 0, "Burakos, Party Leader");
    put(&mut g, 0, "Yotian Medic"); // a Cleric
    put(&mut g, 0, "Merfolk Looter"); // a Rogue
    put(&mut g, 0, "Triton Shorestalker"); // another Rogue
    put(&mut g, 0, "Grizzly Bears");
    swing(&mut g, &[burakos], 2, first);
    assert_eq!(
        life(&g),
        vec![40, 40, 35, 40],
        "a party of three, and 2 combat damage"
    );
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
}

#[test]
fn burakos_alone_is_one_creature_in_the_party() {
    let mut g = multi(4);
    let burakos = put(&mut g, 0, "Burakos, Party Leader");
    let walker = put(&mut g, 3, "Garruk Wildspeaker");
    g.objects[walker.0 as usize].loyalty = 5;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(burakos, walker));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(
        life(&g),
        vec![40, 40, 40, 39],
        "its controller is the defending player"
    );
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

// ---- Deathbringer Regent ----

#[test]
fn deathbringer_regent_sweeps_with_five_others() {
    let mut g = multi(4);
    let mut others: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    others.push(put(&mut g, 2, "Colossal Dreadmaw"));
    let regent = hand(&mut g, 0, "Deathbringer Regent");
    cast_with(&mut g, regent, first);
    assert_eq!(g.obj(regent).zone, Zone::Battlefield);
    assert_eq!(zones(&g, &others), vec![Zone::Graveyard; 5]);
}

#[test]
fn deathbringer_regent_needs_five_others_and_a_cast_from_hand() {
    let mut g = multi(4);
    let mut others: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let regent = hand(&mut g, 0, "Deathbringer Regent");
    cast_with(&mut g, regent, first);
    assert_eq!(zones(&g, &others), vec![Zone::Battlefield; 4], "only four others");

    // Five others now, but it isn't cast.
    let mut g = multi(4);
    others = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    others.push(put(&mut g, 2, "Colossal Dreadmaw"));
    let regent = graveyard(&mut g, 0, "Deathbringer Regent");
    let c = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, c, pick(vec![at(regent)]));
    assert_eq!(g.obj(regent).zone, Zone::Battlefield);
    assert_eq!(zones(&g, &others), vec![Zone::Battlefield; 5]);
}
