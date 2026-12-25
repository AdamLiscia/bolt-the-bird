//! Push 5 core, lane small: small additive pieces (bolt-core game/w5c_small.rs), each tested on a
//! made-up card that opts in. No card script uses them yet; the parked cards they unlock are routed
//! to card lanes. Helpers copied from tests/w4_c_small.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWho};
use bolt_core::game::MAX_SEATS;
use bolt_core::Filter;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Condition, Decision, Effect, Game, Keywords, ObjId, Pending,
    Pick, Scope, Static, Step, Target, Trigger, W5cSmallCond, W5cSmallEffect, W5cSmallWhen, When, Who, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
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
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn creature(name: &str, cost: &str, p: i32, t: i32, k: Keywords, subtypes: &[&str]) -> CardDef {
    let mut d = CardDef::creature(name, cost, p, t, k);
    d.subtypes = subtypes.iter().map(|s| s.to_string()).collect();
    d
}

fn trigger(d: &mut CardDef, when: When, condition: Option<Condition>, effects: Vec<Effect>) {
    let mut ability = Ability::new(vec![], effects);
    ability.condition = condition;
    d.triggers.push(Trigger { when, ability });
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn cast_def(g: &mut Game, def: usize) -> ObjId {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    run(g, first);
    c
}

/// Passes to `step` of the active player's turn; no attacks or blocks.
fn drive(g: &mut Game, step: Step) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers.
fn attack(g: &mut Game, who: &[(ObjId, usize)]) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, first);
}

/// Passes until blockers are asked for; the blocks offered then.
fn blocks_offered(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

fn ext(d: &mut CardDef) -> &mut bolt_core::W5cSmallExt {
    &mut d.lp_pb.w5c_small
}

// ---- blocking ----

/// The Drone of Desculpting Blast, Pinnacle Emissary and Station Monitor: "This token can block only
/// creatures with flying."
#[test]
fn a_creature_that_can_block_only_fliers_blocks_only_fliers() {
    let mut g = game_n(2);
    let mut drone = creature("Test Drone", "{0}", 1, 1, Keywords::FLYING, &["Drone"]);
    ext(&mut drone).block_only_fliers = true;
    let drone = made_up(&mut g, drone);
    let plain = creature("Test Faerie", "{0}", 1, 1, Keywords::FLYING, &["Faerie"]);
    let plain = made_up(&mut g, plain);
    let bird = made_up(
        &mut g,
        creature("Test Bird", "{0}", 1, 1, Keywords::FLYING, &["Bird"]),
    );
    assert!(!g.w5cs.on);
    let d = put_def(&mut g, 1, drone);
    assert!(g.w5cs.on);
    let f = put_def(&mut g, 1, plain);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let flier = put_def(&mut g, 0, bird);
    attack(&mut g, &[(bear, 1), (flier, 1)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(d, bear)), "{offered:?}");
    assert!(offered.contains(&(d, flier)));
    assert!(offered.contains(&(f, bear)), "the same creature without the text");
    assert!(offered.contains(&(f, flier)));
}

/// Signal Pest: "This creature can't be blocked except by creatures with flying or reach."
#[test]
fn a_creature_blocked_only_by_flying_or_reach() {
    let mut g = game_n(2);
    let mut pest = creature("Test Pest", "{1}", 2, 1, Keywords::NONE, &["Pest"]);
    ext(&mut pest).unblockable_except_fly_reach = true;
    let pest = made_up(&mut g, pest);
    let bird = made_up(
        &mut g,
        creature("Test Bird", "{0}", 1, 1, Keywords::FLYING, &["Bird"]),
    );
    let spider = made_up(
        &mut g,
        creature("Test Spider", "{0}", 1, 3, Keywords::REACH, &["Spider"]),
    );
    let p = put_def(&mut g, 0, pest);
    let other = put(&mut g, 0, "Grizzly Bears");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let b = put_def(&mut g, 1, bird);
    let s = put_def(&mut g, 1, spider);
    attack(&mut g, &[(p, 1), (other, 1)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(bear, p)), "{offered:?}");
    assert!(offered.contains(&(b, p)));
    assert!(offered.contains(&(s, p)));
    assert!(
        offered.contains(&(bear, other)),
        "only the creature with the text"
    );
}

/// Canopy Cover: "Enchanted creature can't be blocked except by creatures with flying or reach."
#[test]
fn an_aura_makes_its_creature_blocked_only_by_flying_or_reach() {
    for attached in [true, false] {
        let mut g = game_n(2);
        let mut cover = CardDef::creature("Test Cover", "{1}{G}", 0, 0, Keywords::NONE);
        cover.types = Default::default();
        cover.types.enchantment = true;
        cover.subtypes = vec!["Aura".to_string()];
        ext(&mut cover).attached_unblockable_except_fly_reach = true;
        let cover = made_up(&mut g, cover);
        let spider = made_up(
            &mut g,
            creature("Test Spider", "{0}", 1, 3, Keywords::REACH, &["Spider"]),
        );
        let mine = put(&mut g, 0, "Grizzly Bears");
        let aura = put_def(&mut g, 0, cover);
        if attached {
            let zcc = g.obj(mine).zcc;
            g.objects[aura.0 as usize].attached_to = Some((mine, zcc));
        }
        let bear = put(&mut g, 1, "Grizzly Bears");
        let s = put_def(&mut g, 1, spider);
        attack(&mut g, &[(mine, 1)]);
        let offered = blocks_offered(&mut g);
        assert_eq!(offered.contains(&(bear, mine)), !attached, "{offered:?}");
        assert!(offered.contains(&(s, mine)));
    }
}

// ---- triggers ----

fn informant(g: &mut Game) -> usize {
    let mut d = creature("Test Informant", "{2}{U}", 1, 1, Keywords::NONE, &["Rogue"]);
    trigger(
        &mut d,
        When::LaneW5cSmall(W5cSmallWhen::CombatDamageToPlayerOrPlaneswalker),
        None,
        vec![gain(1)],
    );
    made_up(g, d)
}

/// Guildpact Informant: "Whenever this creature deals combat damage to a player or planeswalker",
/// at four seats against a non-adjacent opponent.
#[test]
fn combat_damage_to_a_player_triggers_about_that_player() {
    let mut g = game_n(4);
    let def = informant(&mut g);
    let c = put_def(&mut g, 0, def);
    attack(&mut g, &[(c, 2)]);
    let mut seen = None;
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500);
        if seen.is_none() {
            seen = g
                .triggered
                .iter()
                .chain(g.items.iter())
                .find(|t| t.source == c)
                .map(|t| (t.source, t.amount, t.about));
        }
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(seen, Some((c, 1, Some(2))));
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
}

#[test]
fn combat_damage_to_a_planeswalker_triggers_too() {
    let mut g = game_n(4);
    let def = informant(&mut g);
    let c = put_def(&mut g, 0, def);
    let walker = g
        .defs
        .iter()
        .position(|d| d.types.planeswalker && !d.token)
        .expect("a planeswalker");
    let w = put_def(&mut g, 2, walker);
    g.objects[w.0 as usize].loyalty = 5;
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500);
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlaneswalker(c, w));
    act(&mut g, Action::FinishAttacks);
    drive(&mut g, Step::Main2);
    assert_eq!(g.obj(w).loyalty, 4);
    assert_eq!(life(&g), vec![41, 40, 40, 40]);
}

#[test]
fn a_blocked_creature_does_not_trigger() {
    let mut g = game_n(2);
    let def = informant(&mut g);
    let c = put_def(&mut g, 0, def);
    let wall = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[(c, 1)]);
    blocks_offered(&mut g);
    act(
        &mut g,
        Action::Block {
            blocker: wall,
            attacker: c,
        },
    );
    act(&mut g, Action::FinishBlocks);
    drive(&mut g, Step::Main2);
    assert_eq!(life(&g), vec![40, 40]);
}

/// Mordor Trebuchet: "Whenever you attack with one or more Goblins and/or Orcs", once.
#[test]
fn attacking_with_either_subtype_triggers_once() {
    for (goblin, orc, bear) in [(true, true, false), (false, true, false), (false, false, true)] {
        let mut g = game_n(4);
        let mut d = creature("Test Trebuchet", "{2}{B}", 1, 4, Keywords::DEFENDER, &["Wall"]);
        trigger(
            &mut d,
            When::LaneW5cSmall(W5cSmallWhen::YouAttackWithEither("Goblin", "Orc")),
            None,
            vec![gain(1)],
        );
        let t = made_up(&mut g, d);
        put_def(&mut g, 0, t);
        let gob = made_up(
            &mut g,
            creature("Test Goblin", "{R}", 1, 1, Keywords::NONE, &["Goblin"]),
        );
        let orc_def = made_up(
            &mut g,
            creature("Test Orc", "{B}", 1, 1, Keywords::NONE, &["Orc"]),
        );
        let mut who = Vec::new();
        if goblin {
            who.push((put_def(&mut g, 0, gob), 2));
        }
        if orc {
            who.push((put_def(&mut g, 0, orc_def), 2));
        }
        if bear {
            who.push((put(&mut g, 0, "Grizzly Bears"), 2));
        }
        attack(&mut g, &who);
        assert_eq!(
            g.players[0].life,
            if bear { 40 } else { 41 },
            "{goblin} {orc} {bear}"
        );
    }
}

// ---- conditions ----

/// A made-up creature with "When this enters, if [cond], you gain 1 life."
fn enters_if(g: &mut Game, cond: W5cSmallCond) -> usize {
    let mut d = creature("Test Condition", "{G}", 1, 1, Keywords::NONE, &["Wolf"]);
    trigger(
        &mut d,
        When::Enters,
        Some(Condition::W5cSmall(cond)),
        vec![gain(1)],
    );
    made_up(g, d)
}

#[test]
fn delirium_needs_four_card_types_in_your_graveyard() {
    for four in [true, false] {
        let mut g = game_n(2);
        let names: &[&str] = if four {
            &["Plains", "Grizzly Bears", "Opt", "Divination"]
        } else {
            &["Plains", "Grizzly Bears", "Opt", "Opt"]
        };
        for n in names {
            g.add_card(0, cid(n), Zone::Graveyard);
        }
        for n in ["Divination", "Sol Ring"] {
            g.add_card(1, cid(n), Zone::Graveyard); // an opponent's don't count
        }
        let def = enters_if(&mut g, W5cSmallCond::Delirium);
        cast_def(&mut g, def);
        assert_eq!(g.players[0].life, if four { 41 } else { 40 });
    }
}

/// Abzan Beastmaster's "the creature with the greatest toughness or tied for it".
#[test]
fn greatest_toughness_counts_ties_and_anyones_creatures() {
    for (theirs, yes) in [(4, true), (5, true), (6, false)] {
        let mut g = game_n(2);
        let wall = made_up(
            &mut g,
            creature("Test Wall", "{0}", 0, 5, Keywords::NONE, &["Wall"]),
        );
        let big = made_up(
            &mut g,
            creature("Test Big", "{0}", 0, theirs, Keywords::NONE, &["Wall"]),
        );
        put_def(&mut g, 0, wall);
        put_def(&mut g, 1, big);
        let def = enters_if(&mut g, W5cSmallCond::ControlGreatestToughness);
        cast_def(&mut g, def);
        assert_eq!(g.players[0].life, if yes { 41 } else { 40 }, "{theirs}");
    }
}

/// Baird, Argivian Recruiter: "a creature with power greater than its base power".
#[test]
fn power_above_base_power_counts_a_counter_but_not_printed_power() {
    for counter in [true, false] {
        let mut g = game_n(2);
        let bear = put(&mut g, 0, "Grizzly Bears");
        if counter {
            g.objects[bear.0 as usize].counters = 1;
        }
        let def = enters_if(&mut g, W5cSmallCond::ControlCreaturePowerAboveBase);
        cast_def(&mut g, def);
        assert_eq!(g.players[0].life, if counter { 41 } else { 40 });
    }
}

/// Ascendant Packleader: "This creature enters with a +1/+1 counter on it if you control a
/// permanent with mana value 4 or greater." The entering creature itself doesn't count.
#[test]
fn enters_with_a_counter_if_you_control_a_permanent_with_mana_value_4() {
    for (big, own_cost, yes) in [
        (true, "{G}", true),
        (false, "{G}", false),
        (false, "{3}{G}", false),
    ] {
        let mut g = game_n(2);
        if big {
            let ogre = made_up(
                &mut g,
                creature("Test Ogre", "{3}{R}", 4, 4, Keywords::NONE, &["Ogre"]),
            );
            put_def(&mut g, 0, ogre);
        }
        let theirs = made_up(
            &mut g,
            creature("Test Theirs", "{5}", 5, 5, Keywords::NONE, &["Golem"]),
        );
        put_def(&mut g, 1, theirs); // an opponent's doesn't count
        let mut d = creature("Test Packleader", own_cost, 2, 1, Keywords::NONE, &["Wolf"]);
        d.enters_counters = Some((
            1,
            Condition::W5cSmall(W5cSmallCond::ControlPermanentManaValueAtLeast(4)),
        ));
        let def = made_up(&mut g, d);
        let c = cast_def(&mut g, def);
        assert_eq!(g.obj(c).counters, i32::from(yes), "{big} {own_cost}");
    }
}

// ---- effects and counts ----

/// Jiang Yanggu, Never Alone: "untap all tokens you control."
#[test]
fn untap_all_tokens_you_control() {
    let mut g = game_n(2);
    let token = g
        .defs
        .iter()
        .position(|d| d.token && d.types.creature)
        .expect("a creature token");
    let treasure = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Treasure")
        .expect("Treasure");
    let mine = put_def(&mut g, 0, token);
    let mine2 = put_def(&mut g, 0, treasure);
    let theirs = put_def(&mut g, 1, token);
    let bear = put(&mut g, 0, "Grizzly Bears");
    for x in [mine, mine2, theirs, bear] {
        g.objects[x.0 as usize].tapped = true;
    }
    let ability = Ability::new(
        vec![],
        vec![Effect::LaneW5cSmall(W5cSmallEffect::UntapAllYourTokens)],
    );
    let def = made_up(&mut g, CardDef::spell("Test Untap", "{G}", true, ability));
    cast_def(&mut g, def);
    let tapped = [mine, mine2, theirs, bear].map(|x| g.obj(x).tapped);
    assert_eq!(tapped, [false, false, true, true]);
}

static HAND: W3cACount = W3cACount::Hand(W3cAWho::You);
static FOUR: W3cACount = W3cACount::Fixed(4);

/// Ivory Tower: "you gain X life, where X is the number of cards in your hand minus 4."
#[test]
fn a_count_minus_four_gains_nothing_below_zero() {
    for (cards, gained) in [(7, 3), (4, 0), (1, 0)] {
        let mut g = game_n(2);
        for c in std::mem::take(&mut g.players[0].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[0].library.push(c);
        }
        let x = W3cACount::Minus(&HAND, &FOUR);
        let run = W3cAEffect::Run(x, W3cADo::GainLife(W3cAWho::You)).effect();
        let def = made_up(
            &mut g,
            CardDef::spell("Test Tower", "{0}", true, Ability::new(vec![], vec![run])),
        );
        let c = g.add_card(0, def, Zone::Hand);
        for _ in 0..cards {
            g.add_card(0, cid("Plains"), Zone::Hand);
        }
        act(&mut g, Action::Cast(c));
        run_all(&mut g);
        assert_eq!(g.players[0].hand.len(), cards);
        assert_eq!(g.players[0].life, 40 + gained, "{cards}");
    }
}

fn run_all(g: &mut Game) {
    run(g, first);
}

/// The Weatherseed Treaty's chapter III: "X is the number of basic land types among lands you
/// control" (all five; then Islands and Forests only, the rest given away).
#[test]
fn domain_counts_basic_land_types_among_your_lands() {
    for (give_away, n) in [(false, 5), (true, 2)] {
        let mut g = game_n(2);
        if give_away {
            let gone: Vec<ObjId> = g
                .permanents(0)
                .filter(|&x| ["Plains", "Swamp", "Mountain"].contains(&g.def_of(x).name.as_str()))
                .collect();
            for x in gone {
                g.objects[x.0 as usize].controller = 1;
            }
        }
        let run = W3cAEffect::Run(W3cACount::Domain, W3cADo::GainLife(W3cAWho::You)).effect();
        let def = made_up(
            &mut g,
            CardDef::spell("Test Domain", "{0}", true, Ability::new(vec![], vec![run])),
        );
        cast_def(&mut g, def);
        assert_eq!(g.players[0].life, 40 + n, "{give_away}");
    }
}

// ---- lords ----

fn lord(scope: Scope) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::FLYING,
        set_colors: None,
        becomes_land: false,
    }
}

fn enchantment(name: &str, s: Static) -> CardDef {
    let mut d = CardDef::creature(name, "{3}{W}", 0, 0, Keywords::NONE);
    d.types = Default::default();
    d.types.enchantment = true;
    d.statics.push(s);
    d
}

/// On Wings of Gold: "Creatures you control that are Zombies and/or tokens get +1/+1 and have
/// flying." A Zombie token gets it once.
#[test]
fn zombies_and_or_tokens_get_it_once() {
    let mut g = game_n(2);
    let wings = made_up(
        &mut g,
        enchantment("Test Wings", lord(Scope::W5cSmallYourSubtypeOrToken("Zombie"))),
    );
    let zombie = made_up(
        &mut g,
        creature("Test Zombie", "{B}", 2, 2, Keywords::NONE, &["Zombie"]),
    );
    let mut zt = creature("Test Zombie Token", "", 1, 1, Keywords::NONE, &["Zombie"]);
    zt.token = true;
    let zt = made_up(&mut g, zt);
    let mut st = creature("Test Soldier Token", "", 1, 1, Keywords::NONE, &["Soldier"]);
    st.token = true;
    let st = made_up(&mut g, st);
    put_def(&mut g, 0, wings);
    let z = put_def(&mut g, 0, zombie);
    let ztok = put_def(&mut g, 0, zt);
    let stok = put_def(&mut g, 0, st);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put_def(&mut g, 1, zt);
    let pt = |g: &Game, x| (g.power(x), g.toughness(x), g.keywords(x).has(Keywords::FLYING));
    assert_eq!(pt(&g, z), (3, 3, true));
    assert_eq!(pt(&g, ztok), (2, 2, true));
    assert_eq!(pt(&g, stok), (2, 2, true));
    assert_eq!(pt(&g, bear), (2, 2, false));
    assert_eq!(pt(&g, theirs), (1, 1, false));
}

/// The Swarmweaver's "Insects and Spiders you control"; an Insect Spider gets it once, and "other"
/// leaves the source out.
#[test]
fn either_subtype_gets_it_once() {
    for other in [false, true] {
        let mut g = game_n(2);
        let mut d = creature("Test Weaver", "{2}{B}{G}", 2, 3, Keywords::NONE, &["Spider"]);
        d.statics
            .push(lord(Scope::W5cSmallYourEither("Insect", "Spider", other)));
        let weaver = made_up(&mut g, d);
        let both = made_up(
            &mut g,
            creature("Test Both", "{G}", 1, 1, Keywords::NONE, &["Insect", "Spider"]),
        );
        let insect = made_up(
            &mut g,
            creature("Test Insect", "{G}", 1, 1, Keywords::NONE, &["Insect"]),
        );
        let w = put_def(&mut g, 0, weaver);
        let b = put_def(&mut g, 0, both);
        let i = put_def(&mut g, 0, insect);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put_def(&mut g, 1, insect);
        let p = |g: &Game, x| g.power(x);
        assert_eq!(p(&g, w), if other { 2 } else { 3 });
        assert_eq!([p(&g, b), p(&g, i), p(&g, bear), p(&g, theirs)], [2, 2, 2, 1]);
    }
}

// ---- picks ----

/// A plain creature-card pick (lanes used `CreatureManaValueAtMost(u32::MAX)` for it).
#[test]
fn a_creature_card_pick_offers_only_creature_cards() {
    let mut g = game_n(2);
    let big = made_up(
        &mut g,
        creature("Test Titan", "{9}{9}", 9, 9, Keywords::NONE, &["Giant"]),
    );
    let titan = g.add_card(0, big, Zone::Graveyard);
    let land = g.add_card(0, cid("Plains"), Zone::Graveyard);
    let spell = g.add_card(0, cid("Opt"), Zone::Graveyard);
    let back = Effect::ReturnPickFromGraveyardToHand(Pick::W5cSmallCreature);
    let def = made_up(
        &mut g,
        CardDef::spell("Test Return", "{0}", false, Ability::new(vec![], vec![back])),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let mut offered = None;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LookPick { .. })) && offered.is_none() {
            offered = Some(l.clone());
        }
        if l.contains(&Action::Pick(titan)) {
            Action::Pick(titan)
        } else {
            l[0]
        }
    });
    let offered = offered.expect("a pick");
    assert!(offered.contains(&Action::Pick(titan)));
    assert!(!offered.contains(&Action::Pick(land)));
    assert!(!offered.contains(&Action::Pick(spell)));
    assert_eq!(g.obj(titan).zone, Zone::Hand);
}

// ---- off by default ----

/// No existing card opts in: the lane's gate stays off in a game of ordinary cards.
#[test]
fn the_gate_stays_off_without_the_lanes_texts() {
    let g = game_n(4);
    assert!(!g.w5cs.on);
    // Only lane Z's scripted cards opt in.
    let opted: Vec<&str> = set("CMD")
        .unwrap()
        .defs
        .iter()
        .filter(|d| {
            let e = &d.lp_pb.w5c_small;
            e.block_only_fliers
                || e.unblockable_except_fly_reach
                || e.attached_unblockable_except_fly_reach
                || e.enters_tapped_unless_life_at_most.is_some()
                || e.unblockable_by_power_at_least.is_some()
        })
        .map(|d| d.name.as_str())
        .collect();
    for name in &opted {
        assert!(
            bolt_cards::scripts::W5_Z_SCRIPTED.contains(name)
                || ["April O'Neil, Kunoichi Trainee"].contains(name) // w5_ha
                || ["Drone"].contains(name) // w5_tk token (Pinnacle Emissary, Station Monitor)
                || ["Lydia Frye"].contains(name), // w5_attack
            "{name} opts in outside lane Z"
        );
    }
}

// ---- lane small2 ----

/// Seat `q`'s turn `turn`, at its first main phase with priority. Played through (cleanup
/// included), not `start_turn`.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn on_battlefield(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

fn creature_token(g: &Game) -> usize {
    g.defs
        .iter()
        .position(|d| d.token && d.types.creature)
        .expect("a creature token")
}

fn small2(e: W5cSmallEffect) -> Effect {
    Effect::LaneW5cSmall(e)
}

/// Raucous Carnival and the other Duskmourn / Murders lands: "This land enters tapped unless a
/// player has 13 or less life." Four seats; the low player is the non-adjacent opponent.
#[test]
fn a_land_enters_tapped_unless_a_player_has_13_or_less_life() {
    for (low, tapped) in [(40, true), (14, true), (13, false), (2, false)] {
        let mut g = game_n(4);
        g.players[2].life = low;
        let mut d = g.defs[cid("Plains")].clone();
        d.name = "Test Carnival".to_string();
        d.types.basic = false;
        d.subtypes.clear();
        d.lp_pb.w5c_small.enters_tapped_unless_life_at_most = Some(13);
        let def = made_up(&mut g, d);
        let land = g.add_card(0, def, Zone::Hand);
        act(&mut g, Action::PlayLand(land));
        assert!(on_battlefield(&g, land));
        assert_eq!(g.obj(land).tapped, tapped, "{low}");
    }
}

/// Goldmeadow Dodger: "This creature can't be blocked by creatures with power 4 or greater."
#[test]
fn a_creature_not_blocked_by_power_4_or_greater() {
    let mut g = game_n(2);
    let mut dodger = creature("Test Dodger", "{W}", 1, 1, Keywords::NONE, &["Kithkin"]);
    ext(&mut dodger).unblockable_by_power_at_least = Some(4);
    let dodger = made_up(&mut g, dodger);
    let big = made_up(
        &mut g,
        creature("Test Big", "{4}", 4, 4, Keywords::FLYING, &["Giant"]),
    );
    let three = made_up(
        &mut g,
        creature("Test Three", "{3}", 3, 3, Keywords::NONE, &["Giant"]),
    );
    let d = put_def(&mut g, 0, dodger);
    let other = put(&mut g, 0, "Grizzly Bears");
    let b = put_def(&mut g, 1, big);
    let t = put_def(&mut g, 1, three);
    assert!(g.w5cs.on);
    attack(&mut g, &[(d, 1), (other, 1)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(b, d)), "{offered:?}");
    assert!(offered.contains(&(t, d)));
    assert!(offered.contains(&(b, other)), "only the creature with the text");
}

/// Kavaron Harrier, Mordor Trebuchet: a token created tapped and attacking, "Sacrifice that token
/// at end of combat."
#[test]
fn a_created_token_is_sacrificed_at_end_of_combat() {
    let mut g = game_n(2);
    let token = creature_token(&g);
    let mut d = creature("Test Harrier", "{R}", 2, 1, Keywords::NONE, &["Robot"]);
    trigger(
        &mut d,
        When::Attacks,
        None,
        vec![
            Effect::CreateTokensTappedAndAttacking { def: token, n: 1 },
            small2(W5cSmallEffect::SacrificeCreatedAtEndOfCombat),
        ],
    );
    let def = made_up(&mut g, d);
    let h = put_def(&mut g, 0, def);
    let before: Vec<ObjId> = g.battlefield.clone();
    attack(&mut g, &[(h, 1)]);
    let made: Vec<ObjId> = g
        .battlefield
        .iter()
        .copied()
        .filter(|x| !before.contains(x))
        .collect();
    assert_eq!(made.len(), 1);
    let t = made[0];
    assert!(g.obj(t).tapped);
    drive(&mut g, Step::EndCombat);
    drive(&mut g, Step::Main2);
    assert!(!on_battlefield(&g, t), "sacrificed at end of combat");
    assert!(on_battlefield(&g, h));
}

/// Daring Piracy, Valduk: "Exile it at the beginning of the next end step." Only the tokens just
/// created; a token made earlier stays.
#[test]
fn a_created_token_is_exiled_at_the_next_end_step() {
    let mut g = game_n(2);
    let token = creature_token(&g);
    let keep = put_def(&mut g, 0, token);
    let ability = Ability::new(
        vec![],
        vec![
            Effect::CreateToken {
                who: Who::You,
                def: token,
                n: 1,
            },
            small2(W5cSmallEffect::ExileCreatedAtEnd),
        ],
    );
    let def = made_up(&mut g, CardDef::spell("Test Piracy", "{R}", false, ability));
    let before: Vec<ObjId> = g.battlefield.clone();
    cast_def(&mut g, def);
    let made: Vec<ObjId> = g
        .battlefield
        .iter()
        .copied()
        .filter(|x| !before.contains(x))
        .collect();
    assert_eq!(made.len(), 1);
    let t = made[0];
    drive(&mut g, Step::Main2);
    assert!(on_battlefield(&g, t), "still here after combat");
    turn_of(&mut g, 4, 1);
    assert!(!on_battlefield(&g, t), "exiled at the end step");
    assert!(
        !matches!(g.obj(t).zone, Zone::Graveyard),
        "exiled, not sacrificed"
    );
    assert!(on_battlefield(&g, keep));
}

/// Merfolk Trickster: "It loses all abilities until end of turn."
#[test]
fn a_creature_loses_all_abilities_until_end_of_turn() {
    let mut g = game_n(2);
    let bird = made_up(
        &mut g,
        creature("Test Bird", "{1}", 1, 1, Keywords::FLYING, &["Bird"]),
    );
    let b = put_def(&mut g, 1, bird);
    let ability = Ability::new(
        vec![Filter::CREATURE],
        vec![small2(W5cSmallEffect::LoseAllAbilitiesEot(0))],
    );
    let def = made_up(&mut g, CardDef::spell("Test Trickster", "{U}", true, ability));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let want = Action::Target(Target::Object(b));
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    });
    assert!(!g.keywords(b).has(Keywords::FLYING), "lost this turn");
    turn_of(&mut g, 4, 1);
    assert!(g.keywords(b).has(Keywords::FLYING), "back next turn");
}

/// Keeper of Kookus: "gains protection from red until end of turn."
#[test]
fn protection_from_a_fixed_color_until_end_of_turn() {
    let mut g = game_n(2);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let mut red = creature("Test Red", "{R}", 2, 2, Keywords::NONE, &["Goblin"]);
    red.colors = [false, false, false, true, false];
    let red = made_up(&mut g, red);
    let r = put_def(&mut g, 1, red);
    let green = put(&mut g, 1, "Grizzly Bears");
    let ability = Ability::new(
        vec![Filter::CREATURE],
        vec![small2(W5cSmallEffect::ProtectionFromColorEot {
            slot: Some(0),
            color: 3,
        })],
    );
    let def = made_up(&mut g, CardDef::spell("Test Kookus", "{R}", true, ability));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let want = Action::Target(Target::Object(mine));
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    });
    let turn = g.turn;
    assert!(g
        .protection_grants
        .iter()
        .any(|x| x.0 == mine && x.2 == [false, false, false, true, false] && x.3 == turn));
    attack(&mut g, &[(mine, 1)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(r, mine)), "{offered:?}");
    assert!(offered.contains(&(green, mine)));
}

/// Barrage of Boulders: "creatures can't block this turn" (a creature that enters later too).
/// Next turn they block again.
#[test]
fn creatures_cant_block_this_turn() {
    let mut g = game_n(2);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let spare = put(&mut g, 0, "Grizzly Bears"); // stays untapped for seat 1's turn
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!g.w5cs.on);
    let ability = Ability::new(vec![], vec![small2(W5cSmallEffect::CreaturesCantBlockThisTurn)]);
    let def = made_up(&mut g, CardDef::spell("Test Barrage", "{R}", false, ability));
    cast_def(&mut g, def);
    let late = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[(mine, 1)]);
    // No block can be declared, so blockers aren't asked for at all.
    let mut guard = 0;
    while g.step != Step::EndCombat {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        if let Pending::DeclareBlockers(_) = g.pending {
            let offered: Vec<Action> = g
                .legal_actions()
                .into_iter()
                .filter(|a| matches!(a, Action::Block { .. }))
                .collect();
            assert!(offered.is_empty(), "{offered:?} {late:?}");
            act(&mut g, Action::FinishBlocks);
        } else {
            act(&mut g, Action::PassPriority);
        }
    }
    assert_eq!(g.players[1].life, 38, "unblocked");
    turn_of(&mut g, 4, 1);
    attack(&mut g, &[(theirs, 0)]);
    let offered = blocks_offered(&mut g);
    assert!(offered.contains(&(spare, theirs)), "{offered:?}");
}

static BARGAINED: [Effect; 1] = [Effect::GainLife { who: Who::You, n: 3 }];
static NOT_BARGAINED: [Effect; 1] = [Effect::GainLife { who: Who::You, n: 1 }];

/// Torch the Tower, Rowan's Grim Search: "If this spell was bargained, ..." The branch runs before
/// the rest of the spell; the player chooses whether to bargain at cast (`Action::CastWith`).
#[test]
fn if_bargained_takes_the_bargained_branch() {
    for bargain in [true, false] {
        let mut g = game_n(2);
        let treasure = g
            .defs
            .iter()
            .position(|d| d.token && d.name == "Treasure")
            .expect("Treasure");
        let t = put_def(&mut g, 0, treasure);
        let ability = Ability::new(
            vec![],
            vec![
                small2(W5cSmallEffect::IfBargained {
                    then: &BARGAINED,
                    otherwise: &NOT_BARGAINED,
                }),
                Effect::LoseLife { who: Who::You, n: 10 },
            ],
        );
        let mut d = CardDef::spell("Test Torch", "{R}", true, ability);
        d.extra_cost = Some(bolt_core::ExtraCost::LpPaBargain);
        let def = made_up(&mut g, d);
        let c = g.add_card(0, def, Zone::Hand);
        let a = if bargain {
            Action::CastWith(c, t)
        } else {
            Action::Cast(c)
        };
        assert!(g.legal_actions().contains(&a), "{a:?}");
        act(&mut g, a);
        run(&mut g, first);
        assert_eq!(g.players[0].life, if bargain { 33 } else { 31 });
        assert_eq!(
            on_battlefield(&g, t),
            !bargain,
            "the bargained Treasure is sacrificed"
        );
    }
}

// ---- lane small3 ----

use bolt_core::game::w3c_a::W3cAOn;
use bolt_core::game::w3c_a::W3cAWhat;
use bolt_core::{Activated, SearchFor, SearchTo, StaticCondition, W5cSmallDiscard, W5cSmallKinds};

const SNOW: W3cAWhat = W3cAWhat {
    snow: true,
    ..W3cAWhat::ANY
};
const SNOW_LAND: W3cAWhat = W3cAWhat {
    snow: true,
    land: true,
    ..W3cAWhat::ANY
};
const NONSNOW_CREATURE: W3cAWhat = W3cAWhat {
    nonsnow: true,
    creature: true,
    ..W3cAWhat::ANY
};
static SNOW_COUNT: W3cACount = W3cACount::Permanents(W3cAWho::You, SNOW);
static OTHER_SNOW: W3cACount = W3cACount::Permanents(W3cAWho::You, SNOW.other());

fn snowy(mut d: CardDef) -> CardDef {
    d.types.snow = true;
    d
}

fn snow_land(g: &mut Game) -> usize {
    let mut d = CardDef::basic_land("Test Snow-Covered Forest", bolt_core::Color::Green);
    d.types.snow = true;
    made_up(g, d)
}

fn pick_object(id: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let want = Action::Target(Target::Object(id));
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    }
}

/// Dead of Winter: "All nonsnow creatures get -X/-X until end of turn, where X is the number of
/// snow permanents you control." Priest of the Haunted Edge's "the number of snow lands you control".
#[test]
fn snow_counts_and_a_nonsnow_group() {
    let mut g = game_n(2);
    let forest = snow_land(&mut g);
    let yeti = made_up(
        &mut g,
        snowy(creature("Test Yeti", "{2}", 3, 3, Keywords::NONE, &["Yeti"])),
    );
    put_def(&mut g, 0, forest);
    put_def(&mut g, 0, forest);
    let y = put_def(&mut g, 0, yeti);
    put_def(&mut g, 1, forest); // not yours: not counted
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = made_up(&mut g, creature("Test Ox", "{3}", 4, 4, Keywords::NONE, &["Ox"]));
    let ox = put_def(&mut g, 1, theirs);
    let shrink = W3cAEffect::Run(
        SNOW_COUNT,
        W3cADo::Pump {
            on: W3cAOn::Each(W3cAWho::Everyone, NONSNOW_CREATURE),
            power: -1,
            toughness: -1,
        },
    )
    .effect();
    let def = made_up(
        &mut g,
        CardDef::spell("Test Winter", "{0}", false, Ability::new(vec![], vec![shrink])),
    );
    cast_def(&mut g, def);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "2/2 gets -3/-3");
    assert_eq!((g.power(ox), g.toughness(ox)), (1, 1));
    assert_eq!((g.power(y), g.toughness(y)), (3, 3), "snow: untouched");

    let lands = W3cAEffect::Run(
        W3cACount::Permanents(W3cAWho::You, SNOW_LAND),
        W3cADo::GainLife(W3cAWho::You),
    )
    .effect();
    let def = made_up(
        &mut g,
        CardDef::spell("Test Priest", "{0}", false, Ability::new(vec![], vec![lands])),
    );
    let before = g.players[0].life;
    cast_def(&mut g, def);
    assert_eq!(g.players[0].life, before + 2);
}

/// Blizzard Brawl's "If you control three or more snow permanents": checked on resolution.
#[test]
fn a_count_condition_on_a_spell() {
    for snow in [2, 3] {
        let mut g = game_n(2);
        let forest = snow_land(&mut g);
        for _ in 0..snow {
            put_def(&mut g, 0, forest);
        }
        let mut ability = Ability::new(vec![], vec![Effect::StopUnlessCondition, gain(5)]);
        ability.condition = Some(Condition::W5cSmall(W5cSmallCond::CountAtLeast(&SNOW_COUNT, 3)));
        let def = made_up(&mut g, CardDef::spell("Test Brawl", "{0}", false, ability));
        cast_def(&mut g, def);
        assert_eq!(g.players[0].life, if snow >= 3 { 45 } else { 40 }, "{snow}");
    }
}

/// Ice-Fang Coatl: "This creature has deathtouch as long as you control at least three other snow
/// permanents." (itself snow, not counted).
#[test]
fn a_static_count_condition_counts_other_snow_permanents() {
    let mut g = game_n(2);
    let forest = snow_land(&mut g);
    let mut coatl = snowy(creature(
        "Test Coatl",
        "{G}{U}",
        1,
        1,
        Keywords::FLYING,
        &["Snake"],
    ));
    let mut s = lord(Scope::This);
    s.power = 0;
    s.toughness = 0;
    s.keywords = Keywords::DEATHTOUCH;
    s.condition = Some(StaticCondition::W5cSmallCountAtLeast(&OTHER_SNOW, 3));
    coatl.statics.push(s);
    let coatl = made_up(&mut g, coatl);
    let c = put_def(&mut g, 0, coatl);
    put_def(&mut g, 0, forest);
    put_def(&mut g, 0, forest);
    put_def(&mut g, 1, forest);
    assert!(
        !g.keywords(c).has(Keywords::DEATHTOUCH),
        "two of yours plus itself"
    );
    put_def(&mut g, 0, forest);
    assert!(g.keywords(c).has(Keywords::DEATHTOUCH));
}

fn hand_pick_offered(g: &mut Game, what: W5cSmallDiscard, victim: usize, take: ObjId) -> Option<Vec<Action>> {
    let ability = Ability::new(
        vec![Filter::PLAYER],
        vec![small2(W5cSmallEffect::ChooseDiscard { slot: 0, what })],
    );
    let def = made_up(g, CardDef::spell("Test Inquisition", "{B}", false, ability));
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    let mut offered = None;
    run(g, |g: &Game| {
        let l = g.legal_actions();
        let target = Action::Target(Target::Player(victim));
        if l.contains(&target) {
            return target;
        }
        if matches!(g.decision, Some(Decision::PickDiscard { .. })) {
            offered = Some(l.clone());
            if l.contains(&Action::Pick(take)) {
                return Action::Pick(take);
            }
        }
        l[0]
    });
    offered
}

/// Inquisition of Kozilek (nonland, mana value 3 or less), Mind Slash (any card, lands included),
/// Divest (artifact or creature), Auntie's Sentence (nonland permanent). Four seats, the
/// non-adjacent opponent.
#[test]
fn a_hand_pick_offers_only_its_kind_of_card() {
    let kinds = W5cSmallKinds {
        artifact: true,
        creature: true,
        ..W5cSmallKinds::default()
    };
    let cases: [(W5cSmallDiscard, [bool; 4]); 4] = [
        // [Plains, Opt, Grizzly Bears, a 4-mana creature]
        (
            W5cSmallDiscard::NonlandManaValueAtMost(3),
            [false, true, true, false],
        ),
        (W5cSmallDiscard::Any, [true, true, true, true]),
        (W5cSmallDiscard::Kinds(kinds), [false, false, true, true]),
        (W5cSmallDiscard::NonlandPermanent, [false, false, true, true]),
    ];
    for (what, want) in cases {
        let mut g = game_n(4);
        let big = made_up(
            &mut g,
            creature("Test Ogre", "{3}{R}", 4, 4, Keywords::NONE, &["Ogre"]),
        );
        for c in std::mem::take(&mut g.players[2].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[2].library.push(c);
        }
        let cards = [
            g.add_card(2, cid("Plains"), Zone::Hand),
            g.add_card(2, cid("Opt"), Zone::Hand),
            g.add_card(2, cid("Grizzly Bears"), Zone::Hand),
            g.add_card(2, big, Zone::Hand),
        ];
        let take = cards[if want[0] { 0 } else { 2 }];
        let offered = hand_pick_offered(&mut g, what, 2, take).expect("a pick");
        let got = cards.map(|c| offered.contains(&Action::Pick(c)));
        assert_eq!(got, want, "{what:?}");
        assert_eq!(g.obj(take).zone, Zone::Graveyard, "{what:?}");
        assert!(g.w5cs.discard_pick.is_none(), "cleared once answered");
    }
}

/// With nothing of the kind in hand, nothing is asked; the core's own nonland pick is unchanged.
#[test]
fn a_hand_pick_with_nothing_to_choose_and_the_core_pick() {
    let mut g = game_n(2);
    for c in std::mem::take(&mut g.players[1].hand) {
        g.objects[c.0 as usize].zone = Zone::Library;
        g.players[1].library.push(c);
    }
    let land = g.add_card(1, cid("Plains"), Zone::Hand);
    let big = made_up(
        &mut g,
        creature("Test Ogre", "{3}{R}", 4, 4, Keywords::NONE, &["Ogre"]),
    );
    let ogre = g.add_card(1, big, Zone::Hand);
    let offered = hand_pick_offered(&mut g, W5cSmallDiscard::NonlandManaValueAtMost(3), 1, land);
    assert!(offered.is_none());
    assert_eq!(g.players[1].hand.len(), 2);
    // The core's ChooseDiscard: every nonland card, as before.
    let ability = Ability::new(vec![Filter::PLAYER], vec![Effect::ChooseDiscard { slot: 0 }]);
    let def = made_up(&mut g, CardDef::spell("Test Core Pick", "{B}", false, ability));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let mut offered = None;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::PickDiscard { .. })) {
            offered = Some(l.clone());
        }
        let target = Action::Target(Target::Player(1));
        if l.contains(&target) {
            target
        } else {
            l[0]
        }
    });
    let offered = offered.expect("a pick");
    assert!(offered.contains(&Action::Pick(ogre)));
    assert!(!offered.contains(&Action::Pick(land)));
}

/// Commune with Spirits: "an enchantment or land card" (here from the graveyard).
#[test]
fn a_kinds_pick_offers_only_those_kinds() {
    let mut g = game_n(2);
    let mut ench = CardDef::creature("Test Charm", "{1}{G}", 0, 0, Keywords::NONE);
    ench.types = Default::default();
    ench.types.enchantment = true;
    let ench = made_up(&mut g, ench);
    let e = g.add_card(0, ench, Zone::Graveyard);
    let land = g.add_card(0, cid("Plains"), Zone::Graveyard);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let kinds = W5cSmallKinds {
        enchantment: true,
        land: true,
        ..W5cSmallKinds::default()
    };
    let back = Effect::ReturnPickFromGraveyardToHand(Pick::W5cSmallAnyOf(kinds));
    let def = made_up(
        &mut g,
        CardDef::spell("Test Commune", "{0}", false, Ability::new(vec![], vec![back])),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let mut offered = None;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LookPick { .. })) && offered.is_none() {
            offered = Some(l.clone());
        }
        if l.contains(&Action::Pick(e)) {
            Action::Pick(e)
        } else {
            l[0]
        }
    });
    let offered = offered.expect("a pick");
    assert!(offered.contains(&Action::Pick(e)));
    assert!(offered.contains(&Action::Pick(land)));
    assert!(!offered.contains(&Action::Pick(bear)));
    assert_eq!(g.obj(e).zone, Zone::Hand);
}

/// Ignite the Beacon: "Search your library for up to two planeswalker cards ... put them into your
/// hand."
#[test]
fn a_search_for_up_to_two_planeswalker_cards() {
    let mut g = game_n(2);
    let mut pw = CardDef::creature("Test Walker", "{3}", 0, 0, Keywords::NONE);
    pw.types = Default::default();
    pw.types.planeswalker = true;
    let pw = made_up(&mut g, pw);
    let walkers: Vec<ObjId> = (0..3).map(|_| g.add_card(0, pw, Zone::Library)).collect();
    let kinds = W5cSmallKinds {
        planeswalker: true,
        ..W5cSmallKinds::default()
    };
    let search = Effect::Search {
        what: SearchFor::W5cSmallAnyOf(kinds),
        to: SearchTo::Hand,
        n: 2,
        kicked_n: None,
    };
    let def = made_up(
        &mut g,
        CardDef::spell("Test Beacon", "{0}", true, Ability::new(vec![], vec![search])),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let mut offered_other = false;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::Search { .. })) {
            offered_other |= l.iter().any(|a| match a {
                Action::Pick(x) => !walkers.contains(x),
                _ => false,
            });
        }
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(x) if walkers.contains(x)))
            .unwrap_or(l[0])
    });
    assert!(!offered_other, "only planeswalker cards");
    let in_hand = walkers.iter().filter(|&&w| g.obj(w).zone == Zone::Hand).count();
    assert_eq!(in_hand, 2);
}

/// Netcaster Spider, Snarespinner: "Whenever this creature blocks a creature with flying".
#[test]
fn blocking_a_creature_with_flying_triggers() {
    for block_flier in [true, false] {
        let mut g = game_n(2);
        let mut spider = creature("Test Spider", "{2}{G}", 2, 3, Keywords::REACH, &["Spider"]);
        trigger(
            &mut spider,
            When::LaneW5cSmall(W5cSmallWhen::BlocksCreatureWithFlying),
            None,
            vec![Effect::GainLife { who: Who::You, n: 3 }],
        );
        let spider = made_up(&mut g, spider);
        let bird = made_up(
            &mut g,
            creature("Test Bird", "{1}", 1, 1, Keywords::FLYING, &["Bird"]),
        );
        let s = put_def(&mut g, 1, spider);
        assert!(g.w5cs.on);
        let flier = put_def(&mut g, 0, bird);
        let bear = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[(flier, 1), (bear, 1)]);
        blocks_offered(&mut g);
        let attacker = if block_flier { flier } else { bear };
        act(&mut g, Action::Block { blocker: s, attacker });
        act(&mut g, Action::FinishBlocks);
        run(&mut g, first);
        assert_eq!(
            g.players[1].life,
            if block_flier { 43 } else { 40 },
            "{block_flier}"
        );
    }
}

/// Sigil of Valor: "Whenever equipped creature attacks alone": it's the trigger's object.
#[test]
fn equipped_creature_attacks_alone_triggers_about_it() {
    for alone in [true, false] {
        let mut g = game_n(2);
        let mut sigil = CardDef::creature("Test Sigil", "{2}", 0, 0, Keywords::NONE);
        sigil.types = Default::default();
        sigil.types.artifact = true;
        sigil.subtypes = vec!["Equipment".to_string()];
        let pump = W3cAEffect::Run(
            W3cACount::Fixed(2),
            W3cADo::Pump {
                on: W3cAOn::Extra,
                power: 1,
                toughness: 1,
            },
        )
        .effect();
        trigger(
            &mut sigil,
            When::LaneW5cSmall(W5cSmallWhen::AttachedAttacksAlone),
            None,
            vec![pump],
        );
        let sigil = made_up(&mut g, sigil);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Grizzly Bears");
        let eq = put_def(&mut g, 0, sigil);
        let zcc = g.obj(bear).zcc;
        g.objects[eq.0 as usize].attached_to = Some((bear, zcc));
        let who: Vec<(ObjId, usize)> = if alone {
            vec![(bear, 1)]
        } else {
            vec![(bear, 1), (other, 1)]
        };
        attack(&mut g, &who);
        assert_eq!(g.power(bear), if alone { 4 } else { 2 }, "{alone}");
        assert_eq!(g.power(other), 2);
    }
}

/// "Whenever equipped creature attacks alone": the unequipped creature attacking alone doesn't.
#[test]
fn an_unequipped_creature_attacking_alone_doesnt_trigger_the_equipment() {
    let mut g = game_n(2);
    let mut sigil = CardDef::creature("Test Sigil", "{2}", 0, 0, Keywords::NONE);
    sigil.types = Default::default();
    sigil.types.artifact = true;
    sigil.subtypes = vec!["Equipment".to_string()];
    trigger(
        &mut sigil,
        When::LaneW5cSmall(W5cSmallWhen::AttachedAttacksAlone),
        None,
        vec![gain(1)],
    );
    let sigil = made_up(&mut g, sigil);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let eq = put_def(&mut g, 0, sigil);
    let zcc = g.obj(other).zcc;
    g.objects[eq.0 as usize].attached_to = Some((other, zcc));
    attack(&mut g, &[(bear, 1)]);
    assert_eq!(g.players[0].life, 40);
}

fn gremlin(g: &mut Game) -> usize {
    let mut d = creature("Test Gremlin", "{1}{G}", 2, 2, Keywords::NONE, &["Gremlin"]);
    d.activated.push(Activated {
        ability: Ability::new(vec![], vec![gain(1)]),
        ..Activated::default()
    });
    made_up(g, d)
}

fn can_activate(g: &Game, id: ObjId) -> bool {
    g.legal_actions().contains(&Action::Activate(id, 0))
}

/// Azorius Arrester: "detain target creature an opponent controls" at four seats, the non-adjacent
/// opponent's: until the detaining player's next turn it can't block, attack or activate.
#[test]
fn detain_lasts_until_your_next_turn() {
    let mut g = game_n(4);
    let def = gremlin(&mut g);
    let gr = put_def(&mut g, 2, def);
    let free = put(&mut g, 2, "Grizzly Bears"); // not detained: blockers are asked for
    let mine = put(&mut g, 0, "Grizzly Bears");
    let ability = Ability::new(vec![Filter::CREATURE], vec![small2(W5cSmallEffect::Detain(0))]);
    let spell = made_up(&mut g, CardDef::spell("Test Arrest", "{W}", false, ability));
    let c = g.add_card(0, spell, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, pick_object(gr));
    assert!(g.w5cs.on);
    attack(&mut g, &[(mine, 2)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.iter().any(|b| b.0 == gr), "{offered:?}");
    assert!(offered.iter().any(|b| b.0 == free));
    turn_of(&mut g, 5, 2);
    assert!(!can_activate(&g, gr), "no activations on its controller's turn");
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 100);
        let attacks_it = g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::AttackPlayer(x, _) | Action::Attack(x) if *x == gr));
        assert!(!attacks_it, "it can't attack");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    turn_of(&mut g, 7, 0);
    turn_of(&mut g, 9, 2);
    assert!(
        can_activate(&g, gr),
        "the detain ended at the start of seat 0's next turn"
    );
}

/// Lavinia of the Tenth: "detain each nonland permanent your opponents control with mana value 4
/// or less" (all opponents; not yours, not lands, not mana value 5).
#[test]
fn detain_each_opponents_nonland_permanent_with_mana_value_4_or_less() {
    let mut g = game_n(4);
    let def = gremlin(&mut g);
    let mut big = creature("Test Big Gremlin", "{4}{G}", 5, 5, Keywords::NONE, &["Gremlin"]);
    big.activated.push(Activated {
        ability: Ability::new(vec![], vec![gain(1)]),
        ..Activated::default()
    });
    let big = made_up(&mut g, big);
    let theirs1 = put_def(&mut g, 1, def);
    let theirs3 = put_def(&mut g, 3, def);
    let large = put_def(&mut g, 3, big);
    let mine = put_def(&mut g, 0, def);
    let ability = Ability::new(
        vec![],
        vec![small2(W5cSmallEffect::DetainOpponentsNonlandMvAtMost(4))],
    );
    let spell = made_up(&mut g, CardDef::spell("Test Lavinia", "{0}", false, ability));
    cast_def(&mut g, spell);
    assert!(can_activate(&g, mine));
    turn_of(&mut g, 6, 3);
    assert!(!can_activate(&g, theirs3));
    assert!(can_activate(&g, large), "mana value 5");
    turn_of(&mut g, 8, 1);
    assert!(can_activate(&g, theirs1), "over after seat 0's turn 7 began");
}

/// Death-Priest of Myrkul: "Skeletons, Vampires, and Zombies you control get +1/+1", each once.
#[test]
fn three_subtypes_get_it_once() {
    let mut g = game_n(2);
    const SUBS: &[&str] = &["Skeleton", "Vampire", "Zombie"];
    let priest = made_up(
        &mut g,
        enchantment("Test Priest", lord(Scope::W5cSmallYourAnyOf(SUBS))),
    );
    let both = made_up(
        &mut g,
        creature(
            "Test Vampire Zombie",
            "{B}",
            1,
            1,
            Keywords::NONE,
            &["Vampire", "Zombie"],
        ),
    );
    let skel = made_up(
        &mut g,
        creature("Test Skeleton", "{B}", 1, 1, Keywords::NONE, &["Skeleton"]),
    );
    put_def(&mut g, 0, priest);
    let b = put_def(&mut g, 0, both);
    let s = put_def(&mut g, 0, skel);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put_def(&mut g, 1, skel);
    assert_eq!([b, s, bear, theirs].map(|x| g.power(x)), [2, 2, 2, 1]);
}

/// Lane small3's gate stays off in a game of ordinary cards: no card uses its triggers.
#[test]
fn lane_small3_triggers_are_unused_by_existing_cards() {
    let block = When::LaneW5cSmall(W5cSmallWhen::BlocksCreatureWithFlying);
    let alone = When::LaneW5cSmall(W5cSmallWhen::AttachedAttacksAlone);
    let used = set("CMD")
        .unwrap()
        .defs
        .iter()
        .filter(|d| d.triggers.iter().any(|t| t.when == block || t.when == alone))
        .filter(|d| !bolt_cards::scripts::W5_Z3_SCRIPTED.contains(&d.name.as_str()))
        .filter(|d| !["Skystinger", "S.H.I.E.L.D. Spy Kit"].contains(&d.name.as_str())) // w5_ha
        .filter(|d| d.name != "Idolized") // w5_attack
        .count();
    assert_eq!(used, 0, "only card lane Z3 uses these triggers");
    let g = game_n(4);
    assert!(g.w5cs.detained.is_empty() && g.w5cs.discard_pick.is_none());
}
