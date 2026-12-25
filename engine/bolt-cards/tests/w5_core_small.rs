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
    let opted = set("CMD")
        .unwrap()
        .defs
        .iter()
        .filter(|d| {
            let e = &d.lp_pb.w5c_small;
            e.block_only_fliers || e.unblockable_except_fly_reach || e.attached_unblockable_except_fly_reach
        })
        .count();
    assert_eq!(opted, 0);
}
