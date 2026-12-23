//! Cards push 4, lane PC9. Scripts in src/scripts/w4_pc9.rs. Helpers copied from handoff/push4/test_helpers.rs.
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


fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &(c, q) in attacks {
        if g.n_players() == 2 || !g.multi_combat {
            act(g, Action::Attack(c));
        } else {
            act(g, Action::AttackPlayer(c, q));
        }
    }
    act(g, Action::FinishAttacks);
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

#[test]
fn every_lane_w4_pc9_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC9_SCRIPTED {
        supported(name);
    }
    // Already supported without a script of this lane (keywords only; Kongming is pre_rb's).
    for name in [
        "Tidehollow Strix",
        "Tower Gargoyle",
        "Deadly Recluse",
        "Plumeveil",
        "Kongming, \"Sleeping Dragon\"",
    ] {
        supported(name);
    }
    // Ready once merged (claims kept):
    // Collective Override: [needs:count] ready once merged: lane A (cards and tokens "for each attacking creature")
    // Gnarling Targ: [needs:count] ready once merged: lane A (pump and grant "Klingons and Warriors", each once)
    // Grilka, Widowed Warrior: [needs:count] ready once merged: lane A ("create that many tapped Treasure tokens")
    // Join the Collective: [needs:count] ready once merged: lane A (creatures destroyed this way that weren't artifacts)
    // Sins of the Father: [needs:count] ready once merged: lane A (life lost per creature card exiled this way)
    // Own the Day: [needs:cost] ready once merged: lane D (reduction per opponent you attacked this turn)
    // McCoy, Not a Bricklayer: [needs:counters] ready once merged: core-w4-p910 ("Creatures you control with counters on them have lifelink", any kind)
    // Sam Kirk, Xenoanthropologist: [needs:keyword-trigger] ready once merged: core-w4-p910 ("Whenever an opponent casts a creature spell")
    // Lattice Library: [needs:keyword-trigger][needs:counters] ready once merged: core-w4-p910 (first spell with {X} each turn), lanes H and V (Fractal with counters equal to the study counters)
    // Court Hussar: [needs:branch] ready once merged: lane B ("sacrifice it unless {W} was spent to cast it")
    // Plague Boiler: [needs:branch][needs:counters] ready once merged: lanes B and H ("sacrifice it. If you do, destroy all nonland permanents"; put or remove a counter)
    // Jar of Eyeballs: [needs:cost][needs:count] ready once merged: lane H ("Remove all eyeball counters") and core-w4-p4 ("look at the top X cards")
    // Parked, Star Trek:
    // Assimilation Assessor: [needs:other] "assimilate a creature card exiled with it": put it onto the battlefield under you with a +1/+1 counter as a Borg artifact creature losing other creature types
    // Cmdr. Troi, Outgoing Empath: [needs:zone-cast][needs:copy] "Target opponent whose turn it is may cast a spell from their hand without paying its mana cost. If they do, you copy that spell ... If they don't, you draw a card"
    // Curzon Dax, Bound by Blood: [needs:choice] "you may put a creature card with mana value 3 or less from your hand onto the battlefield": core-w4-asl's Put has no mana-value kind
    // Ensign Harry Kim, Operations: [needs:cost][needs:keyword-trigger] "Remove two +1/+1 counters from among creatures you control" as a cost; "if it has greater power than" the source
    // Extraction Integrant: [needs:keyword-trigger] granting artifact creatures you control "Whenever a creature blocks this creature, that creature gets -1/-1 until end of turn" (once per blocker)
    // Galvanizing Tenor: [needs:count] "goad up to X target creatures, where X is the number of opponents you attacked this turn": a target count from that number
    // Glory to the Empire!: [needs:keyword-trigger] "Creatures you control have melee": granting melee
    // Hugh, First of Many: [needs:copy] "Artifact spells you cast have replicate {2}{U}": granting replicate
    // Janice Rand, Essential Aide: [needs:keyword-trigger] "Whenever a commander you control enters or attacks, put a +1/+1 counter on it": a trigger that carries that commander
    // Merciful Mandate: [needs:other] "If it's a combat phase, you may end the combat phase"
    // On the Shoulders of Giants: [needs:other] "Historic creatures you control have flying": a static scope for legendary creatures you control
    // One, Borg Evolved: [needs:other] "Artifact creatures you control have ... ward {2}": granting ward to artifact creatures (the rest is possible)
    // Reclamation Specialist: [needs:cost] "Sacrifice an artifact creature": both types at once (core-w4-actcost's types are any-of)
    // Right of Vengeance: [needs:keyword-trigger] "Until end of turn, whenever a creature deals combat damage to you, destroy that creature and create ...": that delayed trigger
    // Rite of Ascension: [needs:count] "for each opponent you attacked this turn, create a tapped and attacking 2/1 red Klingon Warrior": repeated by that count, you choosing whom each one attacks
    // S.S. Botany Bay: [needs:choice] "Each opponent exiles a card from their graveyard. You may exile a card from your graveyard", then "return each creature card you own exiled with it"
    // The Promise of Kahless: [needs:cost][needs:other] "You may sacrifice a Klingon or Warrior. If you do, return all other Klingon and Warrior creature cards from your graveyard"
    // Parked, Reality Fracture:
    // Mass Polymorph: [needs:count] "reveal cards from the top of your library until you reveal that many creature cards": core-w4-p4's Until can't read the number just exiled (lane A's ThisWay)
    // The Ur-Sphinx: [needs:zone-cast] "each player mills that many cards. For each player, you may cast a card that player milled this way without paying its mana cost"
    // Parked, Secrets of Strixhaven:
    // Armored Skyhunter: [needs:choice] "You may put an Aura or Equipment card from among them onto the battlefield ... you may attach it": core-w4-p4 puts it, core-w4-asl attaches only what its own Put put
    // Balefire Liege: [needs:other] "Other red creatures you control get +1/+1", "Other white creatures ...": static scopes by color
    // Relic Retriever: [needs:other] "At the beginning of each end step, if a card left your graveyard this turn": that condition on a trigger
    // Screams from Within: [needs:other] "return this card from your graveyard to the battlefield": an Aura returning by itself, attached to what you choose
    // Spirit of Resilience: [needs:copy] "become a copy of an artifact or creature card from among those cards until end of turn", the cards that left your graveyard
    // Yavimaya Bloomsage: [needs:branch][needs:cost] "if that creature has power 7 or greater"; Channel's "any time you could activate a mana ability, you may pay 1 life. If you do, add {C}"
    // Parked, older precons:
    // Alliance of Arms: [needs:count][needs:token=soldier_1_1_white] join forces with "Each player creates X 1/1 white Soldier creature tokens", X the total paid (EachPlayerMayPayAnyManaForTokens gives each what they paid themselves)
    // Chorus of the Conclave: [needs:cost] "As an additional cost to cast creature spells, you may pay any amount of mana"
    // Crescendo of War: [needs:other] static scopes "Attacking creatures" (anyone's) and "Blocking creatures you control"
    // Fiery Justice: [needs:choice] 5 damage divided over "any number of targets" with a separate "Target opponent": the division covers every target slot
    // Goblin Cadets: [needs:other] an attacker it blocked must stay blocked after "target opponent gains control of it" (CR 509.1h): lppd_give_control drops the block, and is_blocked reads the blocks (read, not run)
    // Gomazoa: [needs:other] "Put this creature and each creature it's blocking on top of their owners' libraries, then those players shuffle"
    // Hooded Horror: [needs:other] "can't be blocked as long as defending player controls the most creatures or is tied for the most"
    // Jötun Grunt: [needs:cost] cumulative upkeep "Put two cards from a single graveyard on the bottom of their owner's library"
    // Molten Disaster: [needs:other] "If this spell was kicked, it has split second"
    // Night Soil: [needs:cost][needs:token=saproling_1_1_green] "Exile two creature cards from a single graveyard" as a cost
    // Punishing Fire: [needs:keyword-trigger] "Whenever an opponent gains life" working from your graveyard
    // Serene Master: [needs:other] "exchange its power and the power of target creature it's blocking until end of combat"
    // Sigil Captain: [needs:branch] "Whenever a creature you control enters, if that creature is 1/1"
    // Springjack Pasture: [needs:cost] "Sacrifice X Goats: Add X mana of any one color. You gain X life": a mana ability with that cost
    // Spurnmage Advocate: [needs:multiplayer] "two target cards from an opponent's graveyard" and "target attacking creature": Ability::same_graveyard also limits the third slot to that opponent's permanents
    // Stormscape Battlemage: [needs:cost] "Kicker {W} and/or {2}{B}": two kickers paid separately
    // Street Spasm: [needs:cost] "Overload {X}{X}{R}{R}": an overload cost with X (core-w4-mass has the damage to creatures without flying you don't control)
    // Trade Secrets: [needs:choice] "you draw up to four cards. That opponent may repeat this process as many times as they choose"
    // Trench Gorger: [needs:count] "search your library for any number of land cards, exile them ... base power and base toughness each equal to the number of cards exiled this way"
    // Vengeful Rebirth: [needs:branch] "If you return a nonland card to your hand this way, Vengeful Rebirth deals damage equal to that card's mana value to any target" (lane F has only a gain-life form)
    // Widespread Panic: [needs:keyword-trigger] "Whenever a spell or ability causes its controller to shuffle their library"
}

#[test]
fn tuvok_redirects_up_to_two_attackers() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Savannah Lions");
    let b = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Llanowar Elves");
    let tuvok = hand(&mut g, 0, "Tuvok, Chief Tactical Officer");
    attack(&mut g, &[(a, 1), (b, 1)]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::DeclareAttackers);
    act(&mut g, Action::Cast(tuvok)); // flash
    let (mut offers, mut asked) = (Vec::new(), Vec::new());
    run(&mut g, |g| {
        let l = g.legal_actions();
        if let Some(Decision::LpPaReselectAttack { attacker }) = g.decision {
            asked.push(attacker);
            assert!(!l.contains(&Action::ChoosePlayer(0)), "not its controller");
            return if attacker == a { Action::ChoosePlayer(2) } else { Action::No };
        }
        let o = object_targets(g);
        assert!(!o.contains(&home) && !o.contains(&tuvok), "attackers only");
        offers.push(o);
        if l.contains(&at_object(a)) {
            at_object(a)
        } else {
            at_object(b)
        }
    });
    assert_eq!(offers, vec![vec![a, b], vec![b]], "two different creatures");
    assert_eq!(asked, vec![a, b]);
    assert_eq!((g.defending_player(a), g.defending_player(b)), (2, 1));
    // "Up to two": none is fine.
    let mut g = multi(4);
    let a = put(&mut g, 0, "Savannah Lions");
    let tuvok = hand(&mut g, 0, "Tuvok, Chief Tactical Officer");
    attack(&mut g, &[(a, 1)]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Cast(tuvok));
    run(&mut g, |g| {
        let l = g.legal_actions();
        *l.iter().find(|a| !matches!(a, Action::Target(_))).expect("may stop")
    });
    assert_eq!(g.defending_player(a), 1);
    // Outside the declare attackers step nothing triggers.
    let mut g = game2();
    let tuvok = hand(&mut g, 0, "Tuvok, Chief Tactical Officer");
    act(&mut g, Action::Cast(tuvok));
    run(&mut g, |g| panic!("asked {:?} {:?}", g.pending, g.decision));
    assert_eq!(g.obj(tuvok).zone, Zone::Battlefield);
}

#[test]
fn eccentric_pestfinder_is_prepared_at_each_end_step_and_makes_a_pest_per_opponent() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Eccentric Pestfinder");
    assert!(g.keywords(p).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert!(!g.is_prepared(p), "no life gained on turn 3");
    // Life gained on seat 1's turn: prepared at that turn's end step.
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let bears = put(&mut g, 1, "Grizzly Bears");
    let kiss = hand(&mut g, 0, "Last Kiss");
    cast_with(&mut g, kiss, pick(vec![Target::Object(bears)]));
    assert_eq!(life(&g)[0], 42);
    assert!(!g.is_prepared(p), "only at the end step");
    turn_of(&mut g, 5, 2);
    assert!(g.is_prepared(p));
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::CastOmen(p));
    settle(&mut g);
    assert!(!g.is_prepared(p));
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 3, "one per opponent");
    for q in 1..4 {
        assert!(tokens(&g, q, "Pest").is_empty());
    }
    let pest = pests[0];
    assert_eq!((g.power(pest), g.toughness(pest)), (1, 1));
    assert_eq!(g.colors_of(pest), [false, false, true, false, true], "black and green");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(pest)]));
    assert_eq!(life(&g)[0], 43, "the Pest died");
}

#[test]
fn furnace_celebration_pays_two_for_two_damage() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Furnace Celebration");
    let feeder = put(&mut g, 0, "Carrion Feeder");
    let sacrifice = |g: &mut Game, yes: bool| {
        let bears = put(g, 0, "Grizzly Bears");
        act(g, Action::Activate(feeder, 0));
        let mut offered = Vec::new();
        run(g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                return if yes { Action::Yes } else { Action::No };
            }
            if l.contains(&Action::Target(Target::Player(2))) {
                offered = l;
                return Action::Target(Target::Player(2));
            }
            *l.iter()
                .find(|a| matches!(a, Action::Pick(x) if *x == bears) || **a == at_object(bears))
                .unwrap_or(&l[0])
        });
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        offered
    };
    let l = sacrifice(&mut g, true);
    assert!(l.contains(&at_object(feeder)) && l.contains(&Action::Target(Target::Player(1))), "any target");
    assert_eq!(life(&g), [40, 40, 38, 40]);
    let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    let before = untapped(&g);
    assert!(!sacrifice(&mut g, false).is_empty());
    assert_eq!(life(&g), [40, 40, 38, 40], "not paid");
    assert_eq!(untapped(&g), before);
    // An opponent's sacrifice doesn't count.
    let theirs = put(&mut g, 1, "Carrion Feeder");
    let elf = put(&mut g, 1, "Llanowar Elves");
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    act(&mut g, Action::Activate(theirs, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Yes) && !l.contains(&Action::Target(Target::Player(2))));
        *l.iter().find(|a| matches!(a, Action::Pick(x) if *x == elf)).unwrap_or(&l[0])
    });
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
}
