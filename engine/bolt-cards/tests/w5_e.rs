//! Cards push 5, lane E. Scripts in src/scripts/w5_e.rs. Helpers copied from handoff/push4/test_helpers.rs
//! (and w4_c_p910's).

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
use common::act;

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

// ---- This lane's helpers ----

fn o(x: ObjId) -> Target {
    Target::Object(x)
}

/// Declares each attacker against its seat, leaving the triggers to resolve.
fn declare(g: &mut Game, attackers: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// `declare`, then every trigger resolves (`yes_or_first`).
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    declare(g, attackers);
    run(g, yes_or_first);
}

/// Passes until seat `p` has priority, in this same step.
fn priority(g: &mut Game, p: usize) {
    let step = (g.turn, g.step);
    while g.pending != Pending::Priority(p) {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
        assert_eq!((g.turn, g.step), step, "the step ended first");
    }
}

/// Seat `p` casts a new `name` at `targets` (as offered in order), and everything resolves; every
/// other question is answered yes, or with the first legal action.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[ObjId]) -> ObjId {
    let c = hand(g, p, name);
    priority(g, p);
    act(g, Action::Cast(c));
    let mut want = targets.to_vec();
    run(g, |g| {
        if let Pending::ChooseTarget(_) = g.pending {
            if let Some(i) = want.iter().position(|&x| can(g, Action::Target(o(x)))) {
                return Action::Target(o(want.remove(i)));
            }
        }
        yes_or_first(g)
    });
    c
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Passes to the next step or phase, resolving anything on the stack.
fn until_step(g: &mut Game, step: Step) {
    advance(g, |g| {
        g.step == step && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn permanents(g: &Game, p: usize) -> usize {
    g.permanents(p).count()
}

#[test]
fn every_lane_w5_e_card_is_supported() {
    // Parked, one line per card:
    // Elegy Acolyte: [needs:keyword-trigger] void — no "a nonland permanent left the battlefield this turn or a spell was warped this turn" condition (its 2/2 colorless Robot artifact token exists)
    // Rubble Rouser: [needs:cost] a mana ability with "Exile a card from your graveyard" in its cost and a reflexive 1 damage to each opponent
    // Vision Quest: [needs:counters] the searched card enters with X additional +1/+1 counters, haste if X is 4 or greater
    // Steal the Show: [needs:choice] target player discards any number of cards, then draws that many — core has it only for you
    // Namor the Sub-Mariner: [needs:count][needs:token=1/1 U Merfolk] tokens for each blue mana symbol in the cast spell's cost (power by Merfolk is lane A's cda)
    // Gutsplitter Gang: [needs:branch][needs:counters] "you may blight 2. If you don't, you lose 3 life" — lane B's May has no blight act
    // Gandalf, Wandering Wizard: [needs:other] its owner shuffles it from the battlefield into their library and draws three
    // Head of the Hunt: [needs:other] a dies-to-exile replacement with a reflexive "when you do" 2/2 green Wolf token
    // Clive's Hideaway: [needs:zone-cast] hideaway's free play only if you control four or more legendary creatures
    // Scolding Administrator: [needs:counters] repartee exists (W4cP910When::YouCastSpellTargetingCreature), but "put those counters" on death moves only +1/+1, stun and keyword counters (PutDeadCountersOn)
    // Noctis, Prince of Lucis: [needs:zone-cast] artifact spells from your graveyard for 3 more life, entering with a finality counter
    // Spellbook Vendor: [needs:branch][needs:token=Sorcerer Role: colorless Aura Role token, "Enchanted creature gets +1/+1 and has 'Whenever this creature attacks, scry 1.'"] pay {1}, when you do create it attached to target creature you control
    // Northampton Farm: [needs:other] linked exile — return the creature card exiled with this land, the rest to hand
    // Dream Harvest: [needs:zone-cast] each opponent exiles until total mana value 5, castable free this turn
    // Along the Crooked Way: [needs:token=0/0 black Goblin Army creature token] amass Goblins (the Army choice exists now: Decision::W3cPAmassArmy); "Goblins and Orcs you control gain menace" untried
    // Leatherhead, Swamp Stalker: [needs:counters][needs:branch] enters with a hexproof counter; "remove a counter from her. When you do" a reflexive destroy targeting after the removal
    // Namazu Trader: [needs:choice] "may sacrifice another creature or artifact" — core's may-sacrifice offers the source itself
    // Combustion Man: [needs:branch] "unless its controller has Combustion Man deal damage to them" — no Decision for the target's controller
    // Rhino, Barreling Brute: [needs:branch] "if you've cast a spell with mana value 4 or greater this turn" — no such condition
    // Esper Origins // Summon: Esper Maduin: [needs:zone-cast] if cast from a graveyard, exile it and return it transformed with a finality counter
    // Hylderblade: [needs:keyword-trigger] void condition (as Elegy Acolyte)
    // Curious Colossus: [needs:other] each creature target opponent controls loses all abilities, becomes a Coward and is base 1/1
    // Way of the Paradox: [needs:keyword-trigger] "whenever you activate a loyalty ability"
    // Crystal Fragments // Summon: Alexander: [needs:other] prevent all damage to your creatures this turn (back's I, II)
    // Entrust the Spark: [needs:branch] "you may sacrifice a planeswalker. If you do" — lane B's acts have no planeswalker sacrifice
    // Karn Liberated: [needs:other] −14 restarts the game; +4's "target player exiles a card from their hand"
    // Lwaxana Troi, Charming Guest: [needs:copy] another creature's triggers doubled while this stays tapped (may-not-untap)
    // Morlun, Devourer of Spiders: [needs:count] its enters trigger deals the X it was cast with (the trigger's own X is 0)
    // Sorcerous Spyglass: [needs:choice] look at an opponent's hand, then choose any card name (Revoker's choice is among cards in the game)
    // Seedship Impact: [needs:branch] "if its mana value was 2 or less" on the destroyed card — W3cHCount::ManaValueOfSlot reads no item as a Condition
    // Aziza, Mage Tower Captain: [needs:copy][needs:cost] "you may tap three untapped creatures you control. If you do, copy that spell"
    // Yuriko, Blade of the Mighty: [needs:other] no casting or activating during combat; "attacks a player alone"
    // The Scarlet Witch: [needs:cost] instants and sorceries with mana value 4 or greater cost X less, X her power
    // Emet-Selch, Unsundered // Hades, Sorcerer of Eld: [needs:zone-cast] the back plays cards from your graveyard during your turn
    // Chorale of the Void: [needs:keyword-trigger] void condition (as Elegy Acolyte)
    // Graft Surgeon: [needs:counters] "put its counters" on death moves only +1/+1, stun and keyword counters (PutDeadCountersOn)
    // Decode Transmissions: [needs:keyword-trigger] void condition (as Elegy Acolyte)
    // Borg Cube: [needs:other] assimilate
    // Dropkick Bomber: [needs:other] no "When this creature deals combat damage" (to anything) trigger to grant
    // Hexhaven Dueling Arena: [needs:other] a target creature becomes prepared — core prepares only the source
    // Fractal Tender: [needs:counters] "if you put a counter on this creature this turn" — W3cHCount::CounterPutOnSourceThisTurn counts anyone's counters
    // Erebos's Intervention: [needs:count] "up to twice X target cards from graveyards" — `up_to_x` is X only
    // Variable Chaser // Arc of Fortune: [needs:other] its prepare spell — each player may discard their hand and draw seven
    // Bre of Clan Stoutarm: [needs:zone-cast] exile until a nonland card, cast free if its mana value is at most the life you gained this turn
    // Pit Automaton: [needs:copy] mana only for activating abilities, and copying the next exhaust ability
    // Radioactive Spider: [needs:other] search for a card that's both a Spider and a Hero
    // Platinum Emperion: [needs:other] your life total can't change
    // Brightglass Gearhulk: [needs:other] search for up to two artifact, creature and/or enchantment cards by mana value
    // Captain America, Super-Soldier: [needs:counters] enters with a shield counter; hexproof for you and other Heroes while it has one
    // Daredevil, Man Without Fear: [needs:branch] exile the top card on attack: +2/+1 only if it's a Hero, playable this turn
    // Hawkeye, Master Marksman: [needs:cost] "pay {1} up to three times. When you do, choose up to that many"
    // Engineered Explosives: [needs:counters] sunburst
    // Judgment of Alexander: [needs:other] prevention with "whenever damage from a creature is prevented this way" commander damage back
    // Miles Morales // Ultimate Spider-Man: [needs:counters] double each kind of counter on each Spider and legendary creature you control; becoming colorless
    // Spider-Woman, Secret Agent: [needs:other] a target that can't become untapped while you control the source
    // Kyoshi Island Plaza: [needs:count] up to X basic lands, X the Shrines you control (LpPaCount has no subtype count)
    // Ninja's Blades: [needs:count] the damaged player loses life equal to the discarded card's mana value, in a granted ability
    // Infinite Guideline Station: [needs:count] "for each multicolored permanent you control" — W3cAWhat has no multicolored test
    // Cowabunga!: [needs:other] a look pick of "a Mutant, Ninja, Turtle, or land card" — Pick::SubtypesAny has no card type
    // Memorial Vault: [needs:zone-cast] exile the top X, X one plus the sacrificed artifact's mana value, playable this turn
    // Surveillance Phantasm: [needs:branch] "as long as you've scried or surveilled this turn" attacking despite defender
    // Guidelight Pathmaker: [needs:branch] searched artifact onto the battlefield if its mana value is 2 or less, otherwise to hand
    // Spider-Man 2099: [needs:branch] can't cast during your first three turns; "played a land or cast a spell from anywhere other than your hand this turn"
    // Cemetery Prowler: [needs:cost] {1} less for each card type shared with cards exiled with it
    // Dr. McCoy, Surly Surgeon: [needs:other] destroy replacement: remove +1/+1 counters and heal instead
    // Command the Stage: [needs:branch] "if an opponent was dealt noncombat damage last turn"; a counter on each other Wizard token
    // Retrieve the Esper: [needs:token=3/3 blue Robot Warrior artifact creature][needs:branch] counters if cast from a graveyard
    // Magitek Scythe: [needs:other] "must be blocked this turn if able" on a target
    // Rune of Mortality: [needs:other] enchant permanent: deathtouch if a creature, "Equipped creature has deathtouch" if an Equipment
    // Rover Blades: [needs:other] an Equipment that becomes a creature comes unattached
    // Nighthowl Pursuer: [needs:branch] "attacks while" checked only as it attacks — core rechecks a trigger's condition on resolution
    // Lake-town Toymaker: [needs:branch] "if you've drawn two or more cards this turn" — no such condition
    // K'un-Lun Warrior: [needs:branch] "you may sacrifice an artifact or discard a card. If you do" — no such act
    // Knight of Malice: [needs:other] hexproof from white; +1/+0 while any player controls a white permanent
    // Peace in Our Time: [needs:branch][needs:multiplayer] each player's beginning of combat: may draw, then can't attack, and a peace counter
    // Quantum Riddler: [needs:other] draw replacement with one or fewer cards in hand
    // Bitter Work: [needs:other] "whenever you attack a player with one or more creatures with power 4 or greater"; earthbend on exhaust
    // Gate Colossus: [needs:other] a trigger from the graveyard on a Gate entering (affinity for Gates is lane D's)
    // Elemental Teachings: [needs:other] opponent-splits land search onto the battlefield — Realms Uncharted's goes to hand
    // Repurposed Enforcer: [needs:count] empower Jace X, X the creatures you control
    // Commune with Beavers: [needs:other] a look pick of "an artifact, creature, or land card"
    // The Legend of Roku // Avatar Roku: [needs:token=4/4 red Dragon creature token with flying and firebending 4] the back's {8}; chapters I-III are card-only now (ExileTopPlayableUntilYourNextTurn three times)
    // Solstice Revelations: [needs:zone-cast] free cast if mana value is less than the Mountains you control
    // Summon: Brynhildr: [needs:zone-cast] play permission "during any turn you put a lore counter on this Saga"
    // Triceraton Commander: [needs:other][needs:token=2/2 W Dinosaur Soldier] X tokens for {X}{X}; other Dinosaurs +1/+1 and flying
    // Daretti, Rocketeer Engineer: [needs:branch][needs:count] optional artifact sacrifice returning the chosen card
    // Prehistoric Pet: [needs:other] "can't be blocked by creatures with greater power"
    // Loot, the Anomaly: [needs:other] negative power assigns combat damage as though positive
    // March of Wretched Sorrow: [needs:cost] exile any number of black cards from hand, {2} less each
    // Emergency Eject: [needs:branch] "its controller creates a Lander" — Who::ControllerOf reads the destroyed card's controller in the graveyard (its owner)
    // The Legend of Kyoshi // Avatar Kyoshi: [needs:count] earthbend X by cards in hand, the land also an Island
    // Skycoach Waypoint: [needs:other] a target creature becomes prepared
    // Fractal Anomaly: [needs:count] a Fractal with X counters, X cards drawn this turn (GrowPc's counts library; lane A's TokenXx sets base P/T)
    // Cerebral Download: [needs:count] surveil X, X the artifacts you control (W3cADo has Scry, not Surveil)
    // Abigale, Poet Laureate // Heroic Stanza: [needs:keyword-trigger] the copied spell half is cast as a creature spell, so she prepares again
    // Goblin Plate Mail: [needs:token=0/0 black Goblin Army creature token][needs:other] then attach this Equipment to the amassed Army
    // Down, Down to Goblin-town: [needs:token=0/0 black Goblin Army creature token] chapters otherwise card-only (Pilfer's discard, 4-chapter saga as G.F. Ifrit)
    // Quintessential Katana: [needs:other] granted "deals combat damage" (to anything) trigger
    // Toph, the First Metalbender: [needs:other] nontoken artifacts you control are lands
    // Dai Li Indoctrination: [needs:choice] a hand choice of a nonland permanent card — ChooseDiscard offers every nonland card
    // Bumi, King of Three Trials: [needs:count] "choose up to X" modes, X the Lesson cards in your graveyard
    // Wisecrack: [needs:branch] "if that creature is attacking" damage to its controller
    // Killian's Confidence: [needs:other] a combat damage trigger from the graveyard
    // Red Guardian, Super-Soldier: [needs:other] target creature that dealt damage this turn
    // Teyo, Lightshield Expert: [needs:counters] a loyalty counter on the target if it's a planeswalker (no slot-is-planeswalker branch)
    // Taster of Wares: [needs:count][needs:zone-cast] reveal X cards from hand for each Goblin; cast the exiled card while you control this
    // Uneasy Partings: [needs:cost] {1} less if it targets an attacking nontoken creature
    // Mental Modulation: [needs:cost] {1} less during your turn — no W3cDCond for it
    // Kaito, Dancing Shadow: [needs:other][needs:token=2/2 colorless Drone artifact creature with deathtouch and "When this token leaves the battlefield, each opponent loses 2 life and you gain 2 life."] return one of the creatures; loyalty abilities twice
    // Exchange of Words: [needs:other] exchange text boxes
    // Mondo Gecko: [needs:choice] becomes the color of your choice with hexproof from it
    // Poison the Waters: [needs:choice] a hand choice of an artifact or creature card
    for name in bolt_cards::scripts::W5_E_SCRIPTED {
        supported(name);
    }
}

#[test]
fn tragedy_feaster_sacrifices_unless_you_gained_life() {
    let mut g = game2();
    put(&mut g, 0, "Tragedy Feaster");
    let before = permanents(&g, 0);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(permanents(&g, 0), before - 1, "a permanent of your choice");
    // Life gained this turn: nothing.
    let mut g = game2();
    put(&mut g, 0, "Tragedy Feaster");
    cast(&mut g, 0, "Break Under Pressure", &[]);
    assert_eq!(life(&g)[0], 42);
    let before = permanents(&g, 0);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(permanents(&g, 0), before);
}

#[test]
fn exdeath_gains_life_and_transforms_with_six_permanent_cards() {
    let mut g = game2();
    let x = cast(
        &mut g,
        0,
        "Exdeath, Void Warlock // Neo Exdeath, Dimension's End",
        &[],
    );
    assert_eq!(life(&g)[0], 43);
    for _ in 0..5 {
        graveyard(&mut g, 0, "Plains");
    }
    graveyard(&mut g, 0, "Shock");
    turn_of(&mut g, 4, 1);
    assert!(!g.obj(x).transformed, "five permanent cards and an instant");
    graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| g.turn == 6);
    assert!(g.obj(x).transformed);
    let permanent_cards = g.players[0]
        .graveyard
        .iter()
        .filter(|&&c| {
            let t = g.def_of(c).types;
            t.land || t.creature || t.artifact || t.enchantment || t.planeswalker
        })
        .count() as i32;
    assert!(permanent_cards >= 6 && g.players[0].graveyard.len() as i32 > permanent_cards);
    assert_eq!(
        pt(&g, x),
        (permanent_cards, 3),
        "power: the permanent cards in your graveyard"
    );
    assert!(g.keywords(x).has(Keywords::TRAMPLE));
}

#[test]
fn break_under_pressure_hits_the_target_opponent_at_four_seats() {
    let mut g = game_n(4);
    let small = put(&mut g, 2, "Grizzly Bears");
    let big = put(&mut g, 2, "Serra Angel");
    let other = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Break Under Pressure");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(
        (zone(&g, small), zone(&g, big), zone(&g, other)),
        (Zone::Battlefield, Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(life(&g), [42, 40, 40, 40]);
}

#[test]
fn heroes_hangout_patrol_night_and_date_night_at_four_seats() {
    let mut g = game_n(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Heroes' Hangout");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![o(a), o(b)]));
    for x in [a, b] {
        assert_eq!(pt(&g, x), (3, 2));
        assert!(g.keywords(x).has(Keywords::FIRST_STRIKE));
    }
    let (deep, top) = (library(&mut g, 0, "Lightning Bolt"), library(&mut g, 0, "Shock"));
    let c = hand(&mut g, 0, "Heroes' Hangout");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, |g| {
        assert!(can(g, Action::Pick(deep)) && can(g, Action::Pick(top)));
        Action::Pick(deep)
    });
    assert_eq!((zone(&g, deep), zone(&g, top)), (Zone::Exile, Zone::Exile));
    assert!(can(&g, Action::Cast(deep)) && !can(&g, Action::Cast(top)));
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(deep)), "still, on your next turn");
    turn_of(&mut g, 8, 1);
    priority(&mut g, 0);
    assert!(!can(&g, Action::Cast(deep)));
}

#[test]
fn risky_research_surveils_draws_and_loses_life() {
    let mut g = game2();
    let n = hand_size(&g, 0);
    cast(&mut g, 0, "Risky Research", &[]);
    assert_eq!((hand_size(&g, 0), life(&g)[0]), (n + 2, 38));
}

#[test]
fn hydra_troopers_token_or_mill() {
    let mut g = game2();
    let lib = g.players[0].library.len();
    cast(&mut g, 0, "HYDRA Troopers", &[]);
    assert_eq!(g.players[0].library.len(), lib - 2, "milled two");
    assert!(tokens(&g, 0, "Villain").is_empty());
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Serra Angel");
    let lib = g.players[0].library.len();
    cast(&mut g, 0, "HYDRA Troopers", &[]);
    let v = tokens(&g, 0, "Villain");
    assert_eq!((v.len(), g.players[0].library.len()), (1, lib));
    assert!(g.obj(v[0]).tapped && g.keywords(v[0]).has(Keywords::MENACE));
    assert_eq!(pt(&g, v[0]), (2, 1));
}

#[test]
fn thoughtweft_charge_draws_if_a_creature_entered() {
    let mut g = game2();
    let x = put(&mut g, 1, "Grizzly Bears");
    let n = hand_size(&g, 0);
    cast(&mut g, 0, "Thoughtweft Charge", &[x]);
    assert_eq!((pt(&g, x), hand_size(&g, 0)), ((5, 5), n));
    cast(&mut g, 0, "Grizzly Bears", &[]);
    let n = hand_size(&g, 0);
    cast(&mut g, 0, "Thoughtweft Charge", &[x]);
    assert_eq!((pt(&g, x), hand_size(&g, 0)), ((8, 8), n + 1));
}

#[test]
fn restless_bloodseeker_makes_blood_and_transforms() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Restless Bloodseeker // Bloodsoaked Reveler");
    advance(&mut g, |g| g.turn == 4);
    assert!(tokens(&g, 0, "Blood").is_empty(), "no life gained");
    turn_of(&mut g, 7, 0);
    cast(&mut g, 0, "Break Under Pressure", &[]);
    advance(&mut g, |g| g.turn == 8);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
    turn_of(&mut g, 11, 0);
    cast(&mut g, 0, "Break Under Pressure", &[]);
    advance(&mut g, |g| g.turn == 12);
    turn_of(&mut g, 15, 0);
    let blood = tokens(&g, 0, "Blood");
    assert_eq!(blood.len(), 2);
    act(&mut g, Action::ActivateWith(x, 0, blood[0]));
    settle(&mut g);
    assert!(g.obj(x).transformed);
    assert!(tokens(&g, 0, "Blood").is_empty(), "both sacrificed");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(life(&g), [46, 38, 38, 38]);
}

#[test]
fn toph_the_blind_bandit_earthbends_and_counts_land_counters() {
    let mut g = game2();
    let land = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let t = cast(&mut g, 0, "Toph, the Blind Bandit", &[land]);
    assert_eq!(counters(&g, land), 2);
    assert_eq!(pt(&g, t), (2, 3));
}

#[test]
fn divert_disaster_counters_or_makes_a_lander() {
    for pays in [false, true] {
        let mut g = game2();
        let shock = hand(&mut g, 1, "Shock");
        priority(&mut g, 1);
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Player(0)));
        priority(&mut g, 0);
        let c = hand(&mut g, 0, "Divert Disaster");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(o(shock)));
        let mut asked = None;
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::MayPay { .. })) {
                asked = Some(g.pending);
                return if pays { Action::Yes } else { Action::No };
            }
            first(g)
        });
        assert_eq!(asked, Some(Pending::Decide(1)));
        assert_eq!(tokens(&g, 0, "Lander").len(), usize::from(pays));
        assert_eq!(life(&g)[0], if pays { 38 } else { 40 });
    }
}

#[test]
fn warmaker_gunship_deals_damage_per_artifact() {
    let mut g = game2();
    put(&mut g, 0, "Memnite");
    put(&mut g, 0, "Memnite");
    let angel = put(&mut g, 1, "Serra Angel");
    cast(&mut g, 0, "Warmaker Gunship", &[angel]);
    assert_eq!(g.obj(angel).damage, 3, "two Memnites and itself");
}

#[test]
fn root_manipulation_pumps_and_grants_an_attack_trigger() {
    let mut g = game2();
    let x = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Root Manipulation", &[]);
    assert_eq!(pt(&g, x), (4, 4));
    assert!(g.keywords(x).has(Keywords::MENACE));
    let late = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(x, 1), (late, 1)]);
    assert_eq!(life(&g)[0], 41, "only the creature it gave the trigger to");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, x), (2, 2));
}

#[test]
fn darkness_descends_puts_two_counters_on_each_creature() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 1, "Serra Angel"));
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Darkness Descends", &[]);
    assert_eq!((pt(&g, a), pt(&g, b)), ((2, 2), (2, 2)));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn hapatra_shrinks_one_creature_per_opponent_at_four_seats() {
    let mut g = game_n(4);
    graveyard(&mut g, 0, "Shock");
    graveyard(&mut g, 0, "Grizzly Bears");
    let mine = put(&mut g, 0, "Serra Angel");
    let angels: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Serra Angel")).collect();
    let spare = put(&mut g, 2, "Serra Angel");
    cast(&mut g, 0, "Hapatra, the Desert Fang", &angels);
    for &a in &angels {
        assert_eq!(
            pt(&g, a),
            (2, 2),
            "X = 2, the greatest mana value in your graveyard"
        );
    }
    assert_eq!((pt(&g, mine), pt(&g, spare)), ((4, 4), (4, 4)));
}

#[test]
fn tonberry_enters_stunned_and_has_its_knife_on_your_turn() {
    let mut g = game2();
    let x = cast(&mut g, 0, "Tonberry", &[]);
    assert!(g.obj(x).tapped);
    assert_eq!(g.obj(x).stun, 1);
    assert!(g.keywords(x).has(Keywords::FIRST_STRIKE) && g.keywords(x).has(Keywords::DEATHTOUCH));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(x).has(Keywords::FIRST_STRIKE) && !g.keywords(x).has(Keywords::DEATHTOUCH));
    assert!(g.obj(x).tapped, "the stun counter kept it tapped");
}

#[test]
fn loch_mare_removes_counters_to_draw_and_stun() {
    let mut g = game2();
    let x = cast(&mut g, 0, "Loch Mare", &[]);
    assert_eq!(pt(&g, x), (1, 2));
    let n = hand_size(&g, 0);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!((pt(&g, x), hand_size(&g, 0)), ((2, 3), n + 1));
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(x, 1));
    run(&mut g, pick(vec![o(bears)]));
    assert_eq!(pt(&g, x), (4, 5));
    assert!(g.obj(bears).tapped);
    assert_eq!(g.obj(bears).stun, 1);
}

#[test]
fn armor_wars_draws_discounts_and_burns_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Memnite");
    put(&mut g, 0, "Thran Dynamo");
    let hands: Vec<usize> = (0..4).map(|q| hand_size(&g, q)).collect();
    cast(&mut g, 0, "Armor Wars", &[]);
    assert_eq!(hand_size(&g, 0), hands[0] + 2, "one for each artifact");
    for q in 1..4 {
        assert_eq!(hand_size(&g, q), hands[q] + 1, "each opponent");
    }
    // Chapter II: an artifact spell costs {1} less this turn.
    turn_of(&mut g, 7, 0);
    let mine: Vec<ObjId> = g.permanents(0).collect();
    for x in mine {
        g.objects[x.0 as usize].tapped = true;
    }
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(can(&g, Action::Cast(ring)), "{{1}} less: free");
    // Chapter III at a non-adjacent opponent: X is Thran Dynamo's 4.
    advance(&mut g, |g| {
        g.turn == 11 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, first);
    assert_eq!(life(&g), [40, 40, 36, 40]);
}

#[test]
fn eye_of_jace_surveils_then_checks_threshold_at_four_seats() {
    for to_graveyard in [false, true] {
        let mut g = game_n(4);
        let eye = put(&mut g, 0, "Eye of Jace");
        // Turn 7's upkeep: six cards in the graveyard as the surveil asks.
        advance(&mut g, |g| {
            g.turn == 7 && matches!(g.decision, Some(Decision::Surveil { .. }))
        });
        let k = g.players[0].graveyard.len();
        assert!(k <= 6, "{k}");
        for _ in k..6 {
            graveyard(&mut g, 0, "Shock");
        }
        act(&mut g, if to_graveyard { Action::Yes } else { Action::No });
        run(&mut g, first);
        if to_graveyard {
            assert_eq!(zone(&g, eye), Zone::Graveyard, "seven, after the surveil");
            assert_eq!(life(&g), [42, 38, 38, 38]);
        } else {
            assert_eq!(zone(&g, eye), Zone::Battlefield);
            assert_eq!(life(&g), [40, 40, 40, 40]);
        }
    }
}

/// Answers anything but "stop" (`No`) while there's another choice.
fn not_no(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter().copied().find(|&a| a != Action::No).unwrap_or(l[0])
}

#[test]
fn mister_hyde_grows_or_trades_a_counter_for_a_card() {
    let mut g = game2();
    let x = put(&mut g, 0, "Mister Hyde, Monster Within");
    advance(&mut g, |g| {
        g.turn == 5 && g.decision == Some(Decision::ChooseMode)
    });
    act(&mut g, Action::Mode(0));
    run(&mut g, first);
    assert_eq!(counters(&g, x), 1);
    advance(&mut g, |g| {
        g.turn == 7 && g.decision == Some(Decision::ChooseMode)
    });
    let n = hand_size(&g, 0);
    act(&mut g, Action::Mode(1));
    run(&mut g, not_no);
    assert_eq!((counters(&g, x), hand_size(&g, 0)), (0, n + 1));
    // With no counter to remove, no card.
    let mut g = game2();
    put(&mut g, 0, "Mister Hyde, Monster Within");
    advance(&mut g, |g| {
        g.turn == 5 && g.decision == Some(Decision::ChooseMode)
    });
    let n = hand_size(&g, 0);
    act(&mut g, Action::Mode(1));
    run(&mut g, not_no);
    assert_eq!(hand_size(&g, 0), n);
}

#[test]
fn rhys_grants_persist_and_strips_counters() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Rhys, the Evermore", &[bears]);
    cast(&mut g, 0, "Murder", &[bears]);
    let back = named(&g, 0, "Grizzly Bears");
    assert_eq!(back.len(), 1, "persisted");
    assert_eq!(pt(&g, back[0]), (1, 1));
    // Next turn: {W}, {T} takes every counter off.
    turn_of(&mut g, 5, 0);
    let rhys = named(&g, 0, "Rhys, the Evermore")[0];
    act(&mut g, Action::Activate(rhys, 0));
    run(&mut g, |g| {
        if let Pending::ChooseTarget(_) = g.pending {
            return Action::Target(o(back[0]));
        }
        not_no(g)
    });
    assert_eq!(pt(&g, back[0]), (2, 2));
}

#[test]
fn warmaker_gunship_stations_into_a_flying_creature_at_six() {
    let mut g = game2();
    let ship = put(&mut g, 0, "Warmaker Gunship");
    let angel = put(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.types_of(ship).creature);
    priority(&mut g, 0);
    act(&mut g, Action::ActivateWith(ship, 0, angel));
    settle(&mut g);
    assert!(g.obj(angel).tapped);
    assert!(!g.types_of(ship).creature, "four charge counters");
    act(&mut g, Action::ActivateWith(ship, 0, bears));
    settle(&mut g);
    assert!(g.types_of(ship).creature, "six: 6+");
    assert!(g.keywords(ship).has(Keywords::FLYING));
}
