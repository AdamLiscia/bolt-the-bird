//! pool-grow round 4, lane PA: cards grown into the CMD pool (assets/CMD_oracle_ext.json). Engine
//! pieces in game/lp_pa.rs. Each card is tested at 2 and 4 seats.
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
    g
}

fn game2() -> Game {
    game_n(2)
}

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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
fn token_defs() -> bolt_cards::scripts::Tokens {
    bolt_cards::scripts::Tokens::starting_at(set("CMD").unwrap().card_count())
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Taps all but `n` of `p`'s untapped lands.
fn leave_untapped(g: &mut Game, p: usize, n: usize) {
    let lands: Vec<ObjId> = g
        .permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .collect();
    for &x in lands.iter().skip(n) {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn graveyard_has(g: &Game, p: usize, name: &str) -> bool {
    g.players[p].graveyard.iter().any(|&c| g.def_of(c).name == name)
}

/// Answers targets (the first legal one) without passing priority.
fn run_targets_only(g: &mut Game) {
    while matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        act(g, first(g));
    }
}

/// Picks the target `x` when it's offered, else the first legal answer.
fn pick_target(x: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| *a == Action::Target(Target::Object(x)) || *a == Action::Pick(x))
            .unwrap_or(l[0])
    }
}

/// Taps all of `p`'s lands, then untaps one land of each name in `names`.
fn only_lands(g: &mut Game, p: usize, names: &[&str]) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for &x in &lands {
        g.objects[x.0 as usize].tapped = true;
    }
    for name in names {
        let x = *lands
            .iter()
            .find(|&&x| g.obj(x).tapped && g.def_of(x).name == *name)
            .unwrap_or_else(|| panic!("no tapped {name}"));
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Casts `c` (it must be legal now).
fn cast(g: &mut Game, c: ObjId) {
    let l = g.legal_actions();
    assert!(
        l.contains(&Action::Cast(c)),
        "can't cast {}: {l:?}",
        g.def_of(c).name
    );
    act(g, Action::Cast(c));
}

fn on_battlefield(g: &Game, name: &str) -> bool {
    (0..g.n_players()).any(|p| g.permanents(p).any(|x| g.def_of(x).name == name))
}

/// Player 0 attacks with `c` (the next opponent at more than two seats), then passes to the end step.
fn attack_to_end(g: &mut Game, c: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::Attack(c));
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::End);
}

#[test]
fn every_round_four_card_of_lane_pa_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R4_PA_SCRIPTED {
        supported(name);
        assert!(cid(name) >= set("CMD").unwrap().base, "{name} is a grown card");
    }
}

#[test]
fn angel_of_despair_destroys_any_permanent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let land = put(&mut g, n - 1, "Forest");
        let angel = hand(&mut g, 0, "Angel of Despair");
        cast(&mut g, angel);
        run(&mut g, pick_target(land));
        assert_eq!(g.obj(land).zone, Zone::Graveyard);
    }
}

#[test]
fn void_rend_destroys_a_nonland_permanent_and_cant_be_countered() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let rend = hand(&mut g, 0, "Void Rend");
        assert!(g.def_of(rend).uncounterable);
        cast(&mut g, rend);
        let lands = g.legal_actions().contains(&Action::Target(Target::Object(
            g.permanents(n - 1).find(|&x| g.types_of(x).land).unwrap(),
        )));
        assert!(!lands, "a land isn't a legal target");
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    }
}

#[test]
fn spellbook_lifts_the_hand_size_limit() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Spellbook");
        for _ in 0..12 {
            hand(&mut g, 0, "Grizzly Bears");
        }
        let before = g.players[0].hand.len();
        advance(&mut g, |g| g.active != 0);
        assert_eq!(g.players[0].hand.len(), before);
    }
}

#[test]
fn dragonlords_servant_makes_dragons_cost_one_less() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let dragon = hand(&mut g, 0, "Wrathful Red Dragon");
        only_lands(&mut g, 0, &["Mountain", "Mountain", "Mountain", "Mountain"]);
        assert!(!g.legal_actions().contains(&Action::Cast(dragon)));
        put(&mut g, 0, "Dragonlord's Servant");
        cast(&mut g, dragon);
        settle(&mut g);
        assert!(on_battlefield(&g, "Wrathful Red Dragon"));
    }
}

#[test]
fn draconic_lore_costs_two_less_with_a_dragon_and_draws_three() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let lore = hand(&mut g, 0, "Draconic Lore");
        only_lands(&mut g, 0, &["Island", "Plains", "Plains", "Plains"]);
        assert!(!g.legal_actions().contains(&Action::Cast(lore)));
        put(&mut g, 0, "Wrathful Red Dragon");
        let h = g.players[0].hand.len();
        cast(&mut g, lore);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h - 1 + 3);
    }
}

#[test]
fn reprieve_returns_a_spell_to_its_owners_hand_and_draws() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let reprieve = hand(&mut g, 0, "Reprieve");
        cast(&mut g, bears);
        let h = g.players[0].hand.len();
        cast(&mut g, reprieve);
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).zone, Zone::Hand);
        assert_eq!(
            g.players[0].hand.len(),
            h - 1 + 1 + 1,
            "the Bears back, Reprieve gone, a card drawn"
        );
    }
}

#[test]
fn kraum_draws_when_an_opponent_casts_their_second_spell() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Kraum, Ludevic's Opus");
        let q = n - 1;
        let first_opt = hand(&mut g, q, "Opt");
        let second_opt = hand(&mut g, q, "Opt");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast(&mut g, bears);
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        let h = g.players[0].hand.len();
        act(&mut g, Action::Cast(first_opt));
        assert!(
            g.triggered.is_empty() && g.items.len() == 2,
            "the first spell doesn't trigger"
        );
        act(&mut g, Action::Cast(second_opt));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h + 1, "n={n}");
    }
}

#[test]
fn two_headed_hellkite_draws_two_when_it_attacks() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let hellkite = put(&mut g, 0, "Two-Headed Hellkite");
        let h = g.players[0].hand.len();
        attack_to_end(&mut g, hellkite);
        assert_eq!(g.players[0].hand.len(), h + 2);
    }
}

#[test]
fn sarkhans_triumph_finds_a_dragon_creature() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let dragon = top(&mut g, 0, "Wrathful Red Dragon");
        let triumph = hand(&mut g, 0, "Sarkhan's Triumph");
        cast(&mut g, triumph);
        run(&mut g, pick_target(dragon));
        assert_eq!(g.obj(dragon).zone, Zone::Hand);
    }
}

#[test]
fn flood_of_recollection_returns_an_instant_and_exiles_itself() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let opt = graveyard(&mut g, 0, "Opt");
        let flood = hand(&mut g, 0, "Flood of Recollection");
        cast(&mut g, flood);
        run(&mut g, pick_target(opt));
        assert_eq!(g.obj(opt).zone, Zone::Hand);
        assert_eq!(g.obj(flood).zone, Zone::Exile);
    }
}

#[test]
fn bitter_reunion_rummages_two_and_sacrifices_for_haste() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let reunion = hand(&mut g, 0, "Bitter Reunion");
        hand(&mut g, 0, "Grizzly Bears");
        cast(&mut g, reunion);
        let h = g.players[0].hand.len();
        run(&mut g, yes_or_first);
        assert_eq!(g.players[0].hand.len(), h - 1 + 2);
        let fresh = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
        assert!(!g.keywords(fresh).has(Keywords::HASTE));
        act(&mut g, Action::Activate(reunion, 0));
        settle(&mut g);
        assert_eq!(g.obj(reunion).zone, Zone::Graveyard);
        assert!(g.keywords(fresh).has(Keywords::HASTE));
    }
}

#[test]
fn relic_of_sauron_makes_two_mana_and_loots_two() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let relic = put(&mut g, 0, "Relic of Sauron");
        assert_eq!(g.def_of(relic).mana_amount, 2);
        let h = g.players[0].hand.len();
        act(&mut g, Action::Activate(relic, 0));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h + 1);
        assert!(g.obj(relic).tapped);
    }
}

#[test]
fn bogardan_hellkite_divides_five_damage() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let hellkite = hand(&mut g, 0, "Bogardan Hellkite");
        assert!(
            g.keywords(hellkite).has(Keywords::FLASH) || g.def_of(hellkite).keywords.has(Keywords::FLASH)
        );
        cast(&mut g, hellkite);
        settle(&mut g);
        let lost: i32 = life(&g).iter().map(|l| 40 - l).sum();
        assert_eq!(lost + g.obj(hellkite).damage as i32, 5);
    }
}

#[test]
fn dragonlord_atarka_divides_five_among_opponents_creatures() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let a = put(&mut g, n - 1, "Grizzly Bears");
        let b = put(&mut g, n - 1, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let atarka = hand(&mut g, 0, "Dragonlord Atarka");
        cast(&mut g, atarka);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            for x in [a, b] {
                if l.contains(&Action::Target(Target::Object(x))) {
                    return Action::Target(Target::Object(x));
                }
            }
            l[0]
        });
        let hit = |x: ObjId| g.obj(x).zone == Zone::Graveyard || g.obj(x).damage > 0;
        assert!(hit(a) && hit(b), "both targeted");
        assert!(g.obj(a).zone == Zone::Graveyard || g.obj(b).zone == Zone::Graveyard);
        assert_eq!(g.obj(mine).zone, Zone::Battlefield);
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn restoration_seminar_returns_a_nonland_permanent_and_exiles_itself() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let book = graveyard(&mut g, 0, "Spellbook");
        let seminar = hand(&mut g, 0, "Restoration Seminar");
        cast(&mut g, seminar);
        run(&mut g, pick_target(book));
        assert_eq!(g.obj(book).zone, Zone::Battlefield);
        assert_eq!(g.obj(seminar).zone, Zone::Exile);
    }
}

#[test]
fn korlessa_casts_dragons_from_the_top() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Korlessa, Scale Singer");
        let dragon = top(&mut g, 0, "Wrathful Red Dragon");
        cast(&mut g, dragon);
        let bears = top(&mut g, 0, "Grizzly Bears");
        assert!(!g.legal_actions().contains(&Action::Cast(bears)));
    }
}

/// Player 0 casts `spell` with an empty stack, then passes until opponent `q` has priority with it
/// still on the stack.
fn cast_then_give_priority(g: &mut Game, spell: ObjId, q: usize) {
    cast(g, spell);
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

/// The player that `c` (attacking for player 0) attacks: the defending player.
fn defender(g: &Game, c: ObjId) -> usize {
    (1..g.n_players())
        .find(|&q| g.combat.as_ref().is_some_and(|cb| cb.attackers.contains(&c)) && g.players[q].life < 40)
        .unwrap_or(1)
}

#[test]
fn ancient_silver_dragon_draws_a_d20_and_lifts_the_hand_limit_for_good() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let dragon = put(&mut g, 0, "Ancient Silver Dragon");
        let h = g.players[0].hand.len();
        attack_to_end(&mut g, dragon);
        let drawn = g.players[0].hand.len() - h;
        assert!((1..=20).contains(&drawn), "{drawn}");
        assert!(g
            .emblems
            .iter()
            .any(|&(q, k, _)| q == 0 && k == bolt_core::EmblemKind::NoMaxHandSize));
    }
}

#[test]
fn painful_truths_counts_the_colors_spent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let truths = hand(&mut g, 0, "Painful Truths");
        only_lands(&mut g, 0, &["Swamp", "Island", "Mountain"]);
        let h = g.players[0].hand.len();
        cast(&mut g, truths);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h - 1 + 3);
        assert_eq!(g.players[0].life, 40 - 3);
        // All black: X is 1.
        let truths = hand(&mut g, 0, "Painful Truths");
        only_lands(&mut g, 0, &["Swamp", "Swamp", "Swamp"]);
        let h = g.players[0].hand.len();
        cast(&mut g, truths);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h - 1 + 1);
        assert_eq!(g.players[0].life, 40 - 4);
    }
}

#[test]
fn thrakkus_doubles_each_dragons_power_when_it_attacks() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let thrakkus = put(&mut g, 0, "Thrakkus the Butcher");
        let dragon = put(&mut g, 0, "Wrathful Red Dragon");
        let bears = put(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::Attack(thrakkus));
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(g.power(dragon), 10);
        assert_eq!(g.power(bears), 2);
        assert_eq!(g.power(thrakkus), 6, "Thrakkus is a Dragon too");
    }
}

#[test]
fn destructive_urge_makes_the_damaged_player_sacrifice_a_land() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let urge = hand(&mut g, 0, "Destructive Urge");
        cast(&mut g, urge);
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(urge).zone, Zone::Battlefield);
        let lands = |g: &Game| {
            (1..n)
                .map(|q| g.permanents(q).filter(|&x| g.types_of(x).land).count())
                .sum::<usize>()
        };
        let before = lands(&g);
        attack_to_end(&mut g, bears);
        assert_eq!(lands(&g), before - 1);
    }
}

#[test]
fn dolmen_gate_prevents_combat_damage_to_your_attackers() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Dolmen Gate");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let q = if n == 2 { 1 } else { g.next_seat(0) };
        let blocker = put(&mut g, q, "Wrathful Red Dragon");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::Attack(bears));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        act(
            &mut g,
            Action::Block {
                blocker,
                attacker: bears,
            },
        );
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| g.step == Step::End);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_eq!(g.obj(blocker).damage, 2, "only damage to attackers is prevented");
    }
}

#[test]
fn energy_field_stops_others_damage_and_leaves_when_a_card_hits_your_graveyard() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let field = put(&mut g, 0, "Energy Field");
        let q = n - 1;
        let bolt = hand(&mut g, q, "Lightning Bolt");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_then_give_priority(&mut g, bears, q);
        act(&mut g, Action::Cast(bolt));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Player(0))) {
                Action::Target(Target::Player(0))
            } else {
                l[0]
            }
        });
        assert_eq!(g.players[0].life, 40);
        assert_eq!(
            g.obj(field).zone,
            Zone::Battlefield,
            "the Bolt went to its owner's graveyard"
        );
        let opt = hand(&mut g, 0, "Opt");
        cast(&mut g, opt);
        settle(&mut g);
        assert_eq!(g.obj(field).zone, Zone::Graveyard);
    }
}

#[test]
fn torbran_adds_two_to_red_damage_to_opponents() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Torbran, Thane of Red Fell");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let q = n - 1;
        cast(&mut g, bolt);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Player(q))) {
                Action::Target(Target::Player(q))
            } else {
                l[0]
            }
        });
        assert_eq!(g.players[q].life, 40 - 5);
        let mine = put(&mut g, 0, "Wrathful Red Dragon");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast(&mut g, bolt);
        run(&mut g, pick_target(mine));
        assert_eq!(g.obj(mine).damage, 3, "not to your own permanents");
    }
}

#[test]
fn the_lord_of_pain_hits_another_player_for_each_first_spell() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "The Lord of Pain");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast(&mut g, bears);
        assert!(matches!(g.pending, Pending::ChooseTarget(_)), "{:?}", g.pending);
        let offered = player_targets(&g);
        assert!(!offered.contains(&0) && offered.len() == n - 1, "{offered:?}");
        settle(&mut g);
        let lost: i32 = life(&g).iter().map(|l| 40 - l).sum();
        assert_eq!(lost, 2);
        let second = hand(&mut g, 0, "Grizzly Bears");
        cast(&mut g, second);
        assert!(
            g.triggered.is_empty() && !matches!(g.pending, Pending::ChooseTarget(_)),
            "only the first spell"
        );
    }
}

#[test]
fn lozhan_hits_for_each_dragon_spells_mana_value() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Lozhan, Dragons' Legacy");
        let dragon = hand(&mut g, 0, "Wrathful Red Dragon");
        let q = n - 1;
        cast(&mut g, dragon);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Player(q))) {
                Action::Target(Target::Player(q))
            } else {
                l[0]
            }
        });
        assert_eq!(g.players[q].life, 40 - 5);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast(&mut g, bears);
        assert!(g.triggered.is_empty() && !matches!(g.pending, Pending::ChooseTarget(_)));
    }
}

#[test]
fn wrathful_red_dragon_redirects_damage_to_a_non_dragon() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let wrathful = put(&mut g, 0, "Wrathful Red Dragon");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let q = n - 1;
        cast(&mut g, bolt);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if g.obj(wrathful).damage == 0 {
                return Action::Target(Target::Object(wrathful)); // the Bolt
            }
            assert!(
                !l.contains(&Action::Target(Target::Object(wrathful))),
                "a Dragon isn't a legal target"
            );
            if l.contains(&Action::Target(Target::Player(q))) {
                Action::Target(Target::Player(q))
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(wrathful).damage, 3);
        assert_eq!(g.players[q].life, 40 - 3);
    }
}

#[test]
fn liesa_returns_your_dead_creatures_at_the_end_step_and_exiles_theirs() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Liesa, Forgotten Archangel");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        for x in [mine, theirs] {
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast(&mut g, bolt);
            run(&mut g, pick_target(x));
        }
        assert_eq!(g.obj(theirs).zone, Zone::Exile);
        assert_eq!(g.obj(mine).zone, Zone::Graveyard);
        advance(&mut g, |g| g.step == Step::Cleanup || g.active != 0);
        assert_eq!(g.obj(mine).zone, Zone::Hand);
    }
}

#[test]
fn renari_gives_dragons_and_artifacts_flash() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Renari, Merchant of Marvels");
        let dragon = hand(&mut g, 0, "Wrathful Red Dragon");
        let book = hand(&mut g, 0, "Spellbook");
        let other = hand(&mut g, 0, "Grizzly Bears");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast(&mut g, bears); // the stack isn't empty: only flash timing
        let l = g.legal_actions();
        assert!(
            l.contains(&Action::Cast(dragon)) && l.contains(&Action::Cast(book)),
            "{l:?}"
        );
        assert!(!l.contains(&Action::Cast(other)));
    }
}

#[test]
fn ureni_puts_a_dragon_from_the_top_eight_onto_the_battlefield() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let dragon = top(&mut g, 0, "Wrathful Red Dragon");
        for _ in 0..3 {
            top(&mut g, 0, "Grizzly Bears");
        }
        let ureni = hand(&mut g, 0, "Ureni of the Unwritten");
        cast(&mut g, ureni);
        run(&mut g, pick_target(dragon));
        assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
        assert_eq!(g.obj(dragon).controller, 0);
    }
}

#[test]
fn demon_of_dark_schemes_shrinks_others_gains_energy_and_reanimates() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let demon = hand(&mut g, 0, "Demon of Dark Schemes");
        cast(&mut g, demon);
        settle(&mut g);
        assert_eq!(
            (g.obj(mine).zone, g.obj(theirs).zone),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(g.players[0].energy, 2);
        g.objects[demon.0 as usize].since_turn = 0;
        assert!(
            !g.legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Activate(d, _) if *d == demon)),
            "needs four energy"
        );
        g.players[0].energy = 4;
        act(&mut g, Action::Activate(demon, 0));
        run(&mut g, pick_target(theirs));
        assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
        assert!(g.obj(theirs).tapped && g.obj(theirs).controller == 0);
        assert_eq!(g.players[0].energy, 0);
    }
}

/// Picks the player `q` when offered, else the first legal answer.
fn pick_player(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(q))) {
            Action::Target(Target::Player(q))
        } else {
            l[0]
        }
    }
}

#[test]
fn spit_flame_burns_and_comes_back_when_a_dragon_enters() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let flame = hand(&mut g, 0, "Spit Flame");
        cast(&mut g, flame);
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(g.obj(flame).zone, Zone::Graveyard);
        let dragon = hand(&mut g, 0, "Wrathful Red Dragon");
        cast(&mut g, dragon);
        run(&mut g, yes_or_first);
        assert_eq!(g.obj(flame).zone, Zone::Hand);
    }
}

#[test]
fn narsets_reversal_copies_a_spell_and_bounces_it() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n - 1;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let reversal = hand(&mut g, 0, "Narset's Reversal");
        cast(&mut g, bolt);
        act(&mut g, Action::Target(Target::Player(q)));
        cast(&mut g, reversal);
        act(&mut g, Action::Target(Target::Object(bolt)));
        run(&mut g, pick_player(q)); // the copy's new target: the same player
        assert_eq!(g.obj(bolt).zone, Zone::Hand);
        assert_eq!(g.players[q].life, 40 - 3, "only the copy resolved");
    }
}

#[test]
fn perplex_counters_unless_its_controller_discards_their_hand() {
    for discard in [false, true] {
        for n in [2, 4] {
            let mut g = game_n(n);
            hand(&mut g, 0, "Opt");
            let bears = hand(&mut g, 0, "Grizzly Bears");
            let perplex = hand(&mut g, 0, "Perplex");
            cast(&mut g, bears);
            cast(&mut g, perplex);
            run(&mut g, |g: &Game| {
                if g.decision == Some(Decision::May) {
                    return if discard { Action::Yes } else { Action::No };
                }
                pick_target(bears)(g)
            });
            if discard {
                assert_eq!(g.obj(bears).zone, Zone::Battlefield);
                assert!(g.players[0].hand.is_empty());
            } else {
                assert_eq!(g.obj(bears).zone, Zone::Graveyard);
                assert!(!g.players[0].hand.is_empty());
            }
        }
    }
}

#[test]
fn perplex_transmutes_for_a_three() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let perplex = hand(&mut g, 0, "Perplex");
        let three = top(&mut g, 0, "Painful Truths");
        act(&mut g, Action::Activate(perplex, 0));
        run(&mut g, pick_target(three));
        assert_eq!(g.obj(three).zone, Zone::Hand);
        assert_eq!(g.obj(perplex).zone, Zone::Graveyard);
    }
}

#[test]
fn obscura_storefront_trades_itself_for_a_tapped_basic_and_a_life() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let store = hand(&mut g, 0, "Obscura Storefront");
        let island = top(&mut g, 0, "Island");
        let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        act(&mut g, Action::PlayLand(store));
        run(&mut g, pick_target(island));
        assert_eq!(g.obj(store).zone, Zone::Graveyard);
        assert_eq!(g.obj(island).zone, Zone::Battlefield);
        assert!(g.obj(island).tapped);
        assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
        assert_eq!(g.players[0].life, 41);
    }
}

#[test]
fn victimize_requires_the_sacrifice_and_returns_two_tapped() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let a = graveyard(&mut g, 0, "Grizzly Bears");
        let b = graveyard(&mut g, 0, "Wrathful Red Dragon");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let victimize = hand(&mut g, 0, "Victimize");
        cast(&mut g, victimize);
        run(&mut g, |g: &Game| {
            if matches!(g.decision, Some(Decision::SacrificeAnother { .. })) {
                assert!(
                    !g.legal_actions().contains(&Action::No),
                    "the sacrifice isn't optional"
                );
                return Action::Pick(elves);
            }
            first(g)
        });
        assert_eq!(g.obj(elves).zone, Zone::Graveyard);
        for x in [a, b] {
            assert_eq!(g.obj(x).zone, Zone::Battlefield);
            assert!(g.obj(x).tapped);
        }
        // With no creature to sacrifice, nothing returns.
        let mut g = game_n(n);
        let a = graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Wrathful Red Dragon");
        let victimize = hand(&mut g, 0, "Victimize");
        cast(&mut g, victimize);
        settle(&mut g);
        assert_eq!(g.obj(a).zone, Zone::Graveyard);
    }
}

#[test]
fn entropic_battlecruiser_punishes_discards_and_empty_hands() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let ship = put(&mut g, 0, "Entropic Battlecruiser");
        assert!(!g.types_of(ship).creature);
        g.objects[ship.0 as usize].kind_counters = 8;
        assert!(g.types_of(ship).creature);
        for q in 1..n {
            hand(&mut g, q, "Grizzly Bears");
        }
        let empty = n - 1;
        while let Some(c) = g.players[empty].hand.pop() {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[empty].library.push(c);
        }
        attack_to_end(&mut g, ship);
        let lost: i32 = (1..n).map(|q| 40 - g.players[q].life).sum();
        assert_eq!(
            lost,
            3 * (n as i32 - 1) + 3,
            "each opponent 3 (discard or empty hand), plus 3 combat"
        );
        assert!(g.players[empty].life <= 40 - 3);
    }
}

#[test]
fn frontier_siege_khans_adds_green_and_dragons_fights() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let siege = hand(&mut g, 0, "Frontier Siege");
        cast(&mut g, siege);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(0)) {
                Action::Mode(0)
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(siege).zone, Zone::Battlefield);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
        });
        let green = g.players[0].pool.iter().filter(|m| m.colors[4]).count();
        assert_eq!(green, 2, "{:?}", g.players[0].pool);

        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let siege = hand(&mut g, 0, "Frontier Siege");
        cast(&mut g, siege);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(1)) {
                Action::Mode(1)
            } else {
                l[0]
            }
        });
        let dragon = hand(&mut g, 0, "Wrathful Red Dragon");
        cast(&mut g, dragon);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                Action::Yes
            } else {
                pick_target(bears)(g)
            }
        });
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    }
}

#[test]
fn rith_makes_a_dragon_after_excess_damage_and_wards_other_dragons() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = token_defs();
        put(&mut g, 0, "Rith, Liberated Primeval");
        let elves = put(&mut g, n - 1, "Llanowar Elves");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast(&mut g, bolt);
        run(&mut g, pick_target(elves));
        advance(&mut g, |g| g.step == Step::Cleanup || g.active != 0);
        let dragons = g.permanents(0).filter(|&x| g.obj(x).def == t.dragon).count();
        assert_eq!(dragons, 1);

        // No excess damage: no Dragon.
        let mut g = game_n(n);
        put(&mut g, 0, "Rith, Liberated Primeval");
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let shock = hand(&mut g, 0, "Shock");
        cast(&mut g, shock);
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        advance(&mut g, |g| g.step == Step::Cleanup || g.active != 0);
        assert_eq!(g.permanents(0).filter(|&x| g.obj(x).def == t.dragon).count(), 0);

        // An opponent's spell targeting another Dragon of Rith's controller triggers ward.
        let wrathful = put(&mut g, 0, "Wrathful Red Dragon");
        let mut g2 = game_n(n);
        put(&mut g2, 0, "Rith, Liberated Primeval");
        let wrathful2 = put(&mut g2, 0, "Wrathful Red Dragon");
        let q = n - 1;
        let bolt = hand(&mut g2, q, "Lightning Bolt");
        let opt = hand(&mut g2, 0, "Opt");
        cast_then_give_priority(&mut g2, opt, q);
        act(&mut g2, Action::Cast(bolt));
        act(&mut g2, Action::Target(Target::Object(wrathful2)));
        assert!(
            !g2.triggered.is_empty() || g2.items.len() >= 3,
            "ward triggered: {:?}",
            g2.pending
        );
        let _ = wrathful;
    }
}

#[test]
fn stasis_skips_untap_steps_until_its_upkeep_cost_goes_unpaid() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let stasis = put(&mut g, 0, "Stasis");
        let q = g.next_seat(0);
        let land = g.permanents(q).find(|&x| g.types_of(x).land).unwrap();
        g.objects[land.0 as usize].tapped = true;
        advance(&mut g, |g| g.active == q && g.step == Step::Main1);
        assert!(g.obj(land).tapped, "the untap step was skipped");
        advance(&mut g, |g| {
            g.active == 0 && matches!(g.decision, Some(Decision::PayUpkeep { .. }))
        });
        act(&mut g, Action::No);
        settle(&mut g);
        assert_eq!(g.obj(stasis).zone, Zone::Graveyard);
    }
}

#[test]
fn boseiju_costs_life_and_makes_instants_and_sorceries_uncounterable() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let boseiju = put(&mut g, 0, "Boseiju, Who Shelters All");
        assert!(g.def_of(boseiju).enters_tapped);
        let triumph = hand(&mut g, 0, "Sarkhan's Triumph");
        only_lands(&mut g, 0, &["Mountain", "Plains", "Boseiju, Who Shelters All"]);
        cast(&mut g, triumph);
        assert!(g.obj(boseiju).tapped, "paid with Boseiju");
        assert_eq!(g.players[0].life, 38);
        assert!(g.obj(triumph).cast_uncounterable);
        settle(&mut g);
    }
}

#[test]
fn cascading_cataracts_turns_five_into_five_of_any_colors() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let falls = put(&mut g, 0, "Cascading Cataracts");
        assert!(g.keywords(falls).has(Keywords::INDESTRUCTIBLE));
        act(&mut g, Action::Activate(falls, 0));
        settle(&mut g);
        let any = g.players[0]
            .pool
            .iter()
            .filter(|m| m.colors.iter().all(|&c| c))
            .count();
        assert_eq!(any, 5, "{:?}", g.players[0].pool);
    }
}

#[test]
fn meteor_crater_makes_a_color_of_a_permanent_you_control() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Meteor Crater");
        let elves = hand(&mut g, 0, "Llanowar Elves");
        only_lands(&mut g, 0, &["Meteor Crater"]);
        assert!(
            !g.legal_actions().contains(&Action::Cast(elves)),
            "no colored permanent"
        );
        put(&mut g, 0, "Grizzly Bears");
        cast(&mut g, elves);
        settle(&mut g);
        assert_eq!(g.obj(elves).zone, Zone::Battlefield);
    }
}

#[test]
fn the_world_tree_gives_lands_any_color_and_fetches_gods() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        only_lands(&mut g, 0, &["Plains"]);
        assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
        put(&mut g, 0, "The World Tree");
        only_lands(&mut g, 0, &["Plains"]);
        cast(&mut g, bolt);
        run(&mut g, pick_player(n - 1));
        assert_eq!(g.players[n - 1].life, 37);

        let mut g = game_n(n);
        let tree = put(&mut g, 0, "The World Tree");
        let iroas = top(&mut g, 0, "Iroas, God of Victory");
        let keranos = top(&mut g, 0, "Keranos, God of Storms");
        act(&mut g, Action::Activate(tree, 0));
        let mut picks = vec![iroas, keranos];
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            for (i, &x) in picks.clone().iter().enumerate() {
                if l.contains(&Action::Pick(x)) {
                    picks.remove(i);
                    return Action::Pick(x);
                }
            }
            l[0]
        });
        assert_eq!(g.obj(tree).zone, Zone::Graveyard);
        assert_eq!(
            (g.obj(iroas).zone, g.obj(keranos).zone),
            (Zone::Battlefield, Zone::Battlefield)
        );
    }
}

#[test]
fn random_encounter_brings_milled_creatures_in_with_haste_until_the_end_step() {
    for n in [2, 4] {
        let mut g = game_n(n);
        while let Some(c) = g.players[0].library.pop() {
            g.objects[c.0 as usize].zone = Zone::Exile;
        }
        let bears = top(&mut g, 0, "Grizzly Bears");
        let dragon = top(&mut g, 0, "Wrathful Red Dragon");
        let opt = top(&mut g, 0, "Opt");
        top(&mut g, 0, "Opt");
        let encounter = hand(&mut g, 0, "Random Encounter");
        cast(&mut g, encounter);
        settle(&mut g);
        for x in [bears, dragon] {
            assert_eq!(g.obj(x).zone, Zone::Battlefield);
            assert!(g.keywords(x).has(Keywords::HASTE));
        }
        assert_eq!(g.obj(opt).zone, Zone::Graveyard);
        advance(&mut g, |g| g.step == Step::Cleanup || g.active != 0);
        assert_eq!((g.obj(bears).zone, g.obj(dragon).zone), (Zone::Hand, Zone::Hand));
    }
}

#[test]
fn scion_of_draco_costs_less_per_basic_type_and_grants_keywords_by_color() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let scion = hand(&mut g, 0, "Scion of Draco");
        only_lands(&mut g, 0, &["Plains", "Island"]);
        cast(&mut g, scion);
        settle(&mut g);
        assert_eq!(g.obj(scion).zone, Zone::Battlefield);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        assert!(g.keywords(bears).has(Keywords::TRAMPLE));
        assert!(!g.keywords(bears).has(Keywords::LIFELINK));
        assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
        assert!(!g.keywords(scion).has(Keywords::TRAMPLE), "colorless");
    }
}

#[test]
fn dragons_fire_deals_three_or_the_beheld_dragons_power() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let big = put(&mut g, n - 1, "Wrathful Red Dragon");
        let fire = hand(&mut g, 0, "Dragon's Fire");
        cast(&mut g, fire);
        run(&mut g, pick_target(big));
        assert_eq!(g.obj(big).damage, 3);

        let mut g = game_n(n);
        let big = put(&mut g, n - 1, "Wrathful Red Dragon");
        let revealed = hand(&mut g, 0, "Wrathful Red Dragon");
        let fire = hand(&mut g, 0, "Dragon's Fire");
        assert!(
            g.legal_actions().contains(&Action::CastWith(fire, revealed)),
            "a Dragon to reveal"
        );
        act(&mut g, Action::CastWith(fire, revealed));
        run(&mut g, pick_target(big));
        assert_eq!(
            g.obj(big).zone,
            Zone::Graveyard,
            "5 damage from the revealed Dragon's power"
        );
    }
}

#[test]
fn naktamun_lorespinner_prepares_with_a_small_hand_and_casts_wheel_of_fortune() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let jackal = put(&mut g, 0, "Naktamun Lorespinner // Wheel of Fortune");
        let in_hand = hand(&mut g, 0, "Naktamun Lorespinner // Wheel of Fortune");
        assert!(
            !g.legal_actions().contains(&Action::CastOmen(in_hand)),
            "the spell half isn't cast from hand"
        );
        // Every hand big: not prepared at the next upkeep.
        for q in 0..n {
            for _ in 0..3 {
                hand(&mut g, q, "Opt");
            }
        }
        advance(&mut g, |g| g.active == 0 && g.step == Step::Main1 && g.turn > 3);
        assert!(!g.is_prepared(jackal));
        // A player with one card (you, so nobody draws before your upkeep): prepared.
        while g.players[0].hand.len() > 1 {
            let c = g.players[0].hand.pop().unwrap();
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[0].library.push(c);
        }
        let turn = g.turn;
        advance(&mut g, |g| {
            g.active == 0 && g.step == Step::Main1 && g.turn > turn
        });
        assert!(g.is_prepared(jackal));
        assert!(g.legal_actions().contains(&Action::CastOmen(jackal)));
        act(&mut g, Action::CastOmen(jackal));
        settle(&mut g);
        assert!(!g.is_prepared(jackal));
        for p in 0..n {
            assert_eq!(g.players[p].hand.len(), 7, "seat {p}");
        }
    }
}

#[test]
fn winter_orb_untapped_lets_each_player_untap_one_land() {
    for n in [2, 4] {
        for orb_tapped in [false, true] {
            let mut g = game_n(n);
            let orb = put(&mut g, n - 1, "Winter Orb"); // anyone's
            let plains = put(&mut g, 0, "Plains");
            let tower = put(&mut g, 0, "Command Tower");
            let forest = put(&mut g, 0, "Forest");
            for x in [plains, tower, forest] {
                g.objects[x.0 as usize].tapped = true;
            }
            g.objects[orb.0 as usize].tapped = orb_tapped;
            advance(&mut g, |g| g.step == Step::Cleanup);
            g.start_turn(5, 0);
            if orb_tapped {
                assert!(g.decision.is_none(), "{n} seats: a tapped Orb does nothing");
                assert!([plains, tower, forest].iter().all(|&x| !g.obj(x).tapped));
                continue;
            }
            assert!(
                matches!(g.decision, Some(Decision::GrowUntapOneNonbasic { .. })),
                "{n} seats: {:?}",
                g.decision
            );
            assert_eq!(g.legal_actions().len(), 3, "basics too, no passing");
            act(&mut g, Action::Pick(forest));
            assert!(!g.obj(forest).tapped && g.obj(plains).tapped && g.obj(tower).tapped);
            assert_eq!(g.step, Step::Upkeep);
        }
    }
}

#[test]
fn fist_of_suns_lets_you_pay_wubrg_rather_than_the_mana_cost() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let atarka = hand(&mut g, 0, "Dragonlord Atarka");
        only_lands(&mut g, 0, &["Plains", "Island", "Swamp", "Mountain", "Forest"]);
        put(&mut g, n - 1, "Fist of Suns"); // an opponent's: not for your spells
        assert!(!g.legal_actions().contains(&Action::CastAlternative(atarka)));
        assert!(!g.legal_actions().contains(&Action::Cast(atarka)));
        put(&mut g, 0, "Fist of Suns");
        assert!(
            g.legal_actions().contains(&Action::CastAlternative(atarka)),
            "five lands pay WUBRG"
        );
        assert!(
            !g.legal_actions().contains(&Action::Cast(atarka)),
            "eight mana it can't pay"
        );
        act(&mut g, Action::CastAlternative(atarka));
        settle(&mut g);
        assert_eq!(g.obj(atarka).zone, Zone::Battlefield);
        assert_eq!(g.players[0].life, 40, "no life paid");
    }
}

#[test]
fn legions_initiative_pumps_red_and_white_and_blinks_your_creatures_until_combat() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let init = put(&mut g, 0, "Legion's Initiative");
        let dragon = put(&mut g, 0, "Wrathful Red Dragon"); // red 5/5
        let bears = put(&mut g, 0, "Grizzly Bears"); // green
        let theirs = put(&mut g, n - 1, "Wrathful Red Dragon");
        assert_eq!((g.power(dragon), g.toughness(dragon)), (6, 5));
        assert_eq!((g.power(bears), g.toughness(bears)), (2, 2));
        assert_eq!(g.power(theirs), 5);
        only_lands(&mut g, 0, &["Mountain", "Plains"]);
        act(&mut g, Action::Activate(init, 0));
        settle(&mut g);
        assert_eq!(g.obj(init).zone, Zone::Exile);
        assert_eq!(
            (g.obj(dragon).zone, g.obj(bears).zone),
            (Zone::Exile, Zone::Exile)
        );
        assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
        advance(&mut g, |g| g.step == Step::BeginCombat || g.combat.is_some());
        for x in [dragon, bears] {
            assert_eq!(g.obj(x).zone, Zone::Battlefield);
            assert!(g.keywords(x).has(Keywords::HASTE));
            assert_eq!(g.obj(x).controller, 0);
        }
        assert_eq!(g.power(dragon), 5, "the Initiative is gone");
    }
}

#[test]
fn rivaz_of_the_claw_casts_a_dragon_from_your_graveyard_once_each_turn_and_exiles_it_when_it_dies() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let rivaz = put(&mut g, 0, "Rivaz of the Claw");
        assert!(g.keywords(rivaz).has(Keywords::MENACE));
        let dragon = graveyard(&mut g, 0, "Wrathful Red Dragon");
        let other = graveyard(&mut g, 0, "Thrakkus the Butcher");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let legal = g.legal_actions();
        assert!(legal.contains(&Action::CastFromGraveyardAs(dragon, bolt_core::game::RIVAZ_CAST)));
        assert!(!legal.contains(&Action::CastFromGraveyardAs(bears, bolt_core::game::RIVAZ_CAST)));
        act(
            &mut g,
            Action::CastFromGraveyardAs(dragon, bolt_core::game::RIVAZ_CAST),
        );
        settle(&mut g);
        assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
        assert!(
            !g.legal_actions()
                .contains(&Action::CastFromGraveyardAs(other, bolt_core::game::RIVAZ_CAST)),
            "once each turn"
        );
        // It dies: exiled.
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        g.objects[dragon.0 as usize].damage = 4;
        cast(&mut g, bolt);
        run(&mut g, pick_target(dragon));
        assert_eq!(g.obj(dragon).zone, Zone::Exile);
    }
}

#[test]
fn rivaz_mana_pays_only_for_dragon_creature_spells() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let rivaz = put(&mut g, 0, "Rivaz of the Claw");
        let lotus = hand(&mut g, 0, "Gilded Lotus");
        let boulder = hand(&mut g, 0, "Boulderborn Dragon");
        only_lands(&mut g, 0, &["Mountain", "Mountain", "Mountain"]);
        assert!(
            g.legal_actions().contains(&Action::Activate(rivaz, 0)),
            "{:?}",
            g.legal_actions()
        );
        act(&mut g, Action::Activate(rivaz, 0));
        while !g.items.is_empty() {
            act(&mut g, Action::PassPriority);
        }
        assert!(g.obj(rivaz).tapped);
        assert!(
            !g.legal_actions().contains(&Action::Cast(lotus)),
            "three lands and Dragon-only mana: not {{5}}"
        );
        assert!(
            g.legal_actions().contains(&Action::Cast(boulder)),
            "a Dragon creature spell for {{5}}"
        );
        cast(&mut g, boulder);
        settle(&mut g);
        assert_eq!(g.obj(boulder).zone, Zone::Battlefield);
    }
}
