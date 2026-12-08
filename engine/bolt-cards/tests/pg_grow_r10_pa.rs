//! pool-grow round 10, lane PA: cards grown into the CMD pool (assets/CMD_oracle_ext.json). Engine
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

/// Resolves the stack by passing priority (no other choices).
fn resolve(g: &mut Game) {
    let mut guard = 0;
    while !g.items.is_empty() || g.decision.is_some() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) && g.decision.is_none() {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
}

#[test]
fn bond_beetle_puts_a_counter_on_a_creature() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let beetle = hand(&mut g, 0, "Bond Beetle");
        cast(&mut g, beetle);
        run(&mut g, pick_target(bears));
        assert_eq!(g.power(bears), 3);
    }
}

#[test]
fn spellslinger_creatures_ping_and_pump_on_noncreature_spells() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Coruscation Mage");
        put(&mut g, 0, "Guttersnipe");
        let talrand = put(&mut g, 0, "Talrand, Sky Summoner");
        let mentor = put(&mut g, 0, "Monastery Mentor");
        let storm = put(&mut g, 0, "Stormcatch Mentor");
        let opt = hand(&mut g, 0, "Opt");
        cast(&mut g, opt);
        settle(&mut g);
        for q in 1..n {
            assert_eq!(g.players[q].life, 40 - 1 - 2, "seat {q}: Mage 1, Guttersnipe 2");
        }
        assert_eq!(tokens(&g, 0, "Drake"), 1);
        assert_eq!(tokens(&g, 0, "Monk"), 1);
        assert_eq!(g.power(mentor), 3, "prowess");
        assert_eq!(g.power(storm), 2, "prowess");
        let _ = talrand;
    }
}

#[test]
fn coruscation_mage_offspring_makes_a_token_copy() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mage = hand(&mut g, 0, "Coruscation Mage");
        assert!(g.legal_actions().contains(&Action::CastKicked(mage)));
        act(&mut g, Action::CastKicked(mage));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Coruscation Mage"), 1);
    }
}

#[test]
fn instant_and_sorcery_discounts() {
    for n in [2, 4] {
        for who in ["Goblin Electromancer", "Stormcatch Mentor", "Haughty Djinn"] {
            let mut g = game_n(n);
            put(&mut g, 0, who);
            let cruise = hand(&mut g, 0, "Impulse"); // {1}{U}
            only_lands(&mut g, 0, &["Island"]);
            assert!(g.legal_actions().contains(&Action::Cast(cruise)), "{who}");
        }
    }
}

#[test]
fn enigma_drake_and_haughty_djinn_count_instants_and_sorceries() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let drake = put(&mut g, 0, "Enigma Drake");
        let djinn = put(&mut g, 0, "Haughty Djinn");
        assert_eq!(g.power(drake), 0);
        graveyard(&mut g, 0, "Opt");
        graveyard(&mut g, 0, "Lightning Bolt");
        graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, n - 1, "Opt");
        assert_eq!((g.power(drake), g.power(djinn)), (2, 2));
        assert_eq!(g.toughness(drake), 4);
    }
}

#[test]
fn thought_scour_mills_two_and_draws() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let scour = hand(&mut g, 0, "Thought Scour");
        let before = (g.players[n - 1].graveyard.len(), g.players[0].hand.len());
        cast(&mut g, scour);
        run(&mut g, pick_player(n - 1));
        assert_eq!(g.players[n - 1].graveyard.len(), before.0 + 2);
        assert_eq!(g.players[0].hand.len(), before.1, "cast one, drew one");
    }
}

#[test]
fn treasure_cruise_delves_and_draws_three() {
    for n in [2, 4] {
        let mut g = game_n(n);
        for _ in 0..7 {
            graveyard(&mut g, 0, "Plains");
        }
        let cruise = hand(&mut g, 0, "Treasure Cruise");
        only_lands(&mut g, 0, &["Island"]);
        assert!(
            g.legal_actions().contains(&Action::Cast(cruise)),
            "delve pays the {{7}}"
        );
        let before = g.players[0].hand.len();
        cast(&mut g, cruise);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before - 1 + 3);
    }
}

#[test]
fn brainstone_and_universal_solvent_sacrifice_for_value() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let stone = put(&mut g, 0, "Brainstone");
        let before = g.players[0].hand.len();
        act(&mut g, Action::Activate(stone, 0));
        settle(&mut g);
        assert_eq!(g.obj(stone).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), before + 1, "three drawn, two put back");

        let solvent = put(&mut g, 0, "Universal Solvent");
        let land = put(&mut g, n - 1, "Forest");
        act(&mut g, Action::Activate(solvent, 0));
        run(&mut g, pick_target(land));
        assert_eq!(
            (g.obj(land).zone, g.obj(solvent).zone),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

#[test]
fn impulse_and_stock_up_dig() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let impulse = hand(&mut g, 0, "Impulse");
        let before = g.players[0].hand.len();
        cast(&mut g, impulse);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before, "one cast, one taken");

        let stock = hand(&mut g, 0, "Stock Up");
        let before = g.players[0].hand.len();
        let lib = g.players[0].library.len();
        cast(&mut g, stock);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before - 1 + 2, "two taken");
        assert_eq!(g.players[0].library.len(), lib - 2, "three to the bottom");
    }
}

#[test]
fn pieces_of_the_puzzle_takes_up_to_two_instants_or_sorceries() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let a = top(&mut g, 0, "Opt");
        let b = top(&mut g, 0, "Grizzly Bears");
        let c = top(&mut g, 0, "Lightning Bolt");
        let d = top(&mut g, 0, "Impulse");
        let pieces = hand(&mut g, 0, "Pieces of the Puzzle");
        cast(&mut g, pieces);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(b)), "not a creature");
            l[0]
        });
        let in_hand = [a, c, d].iter().filter(|&&x| g.obj(x).zone == Zone::Hand).count();
        assert_eq!(in_hand, 2);
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
    }
}

#[test]
fn repeal_bounces_mana_value_x_and_draws() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let repeal = hand(&mut g, 0, "Repeal");
        act(&mut g, Action::CastX(repeal, 2));
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).zone, Zone::Hand);
    }
}

#[test]
fn blue_suns_zenith_draws_x_and_shuffles_itself_in() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let zenith = hand(&mut g, 0, "Blue Sun's Zenith");
        let before = g.players[n - 1].hand.len();
        act(&mut g, Action::CastX(zenith, 3));
        run(&mut g, pick_player(n - 1));
        assert_eq!(g.players[n - 1].hand.len(), before + 3);
        assert_eq!(g.obj(zenith).zone, Zone::Library);
    }
}

#[test]
fn fiery_islet_and_pathway_make_their_colors() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let islet = put(&mut g, 0, "Fiery Islet");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        only_lands(&mut g, 0, &["Fiery Islet"]);
        act(&mut g, Action::Activate(islet, 0));
        while g.decision.is_some() || !g.items.is_empty() {
            let a = if g.decision.is_some() {
                *g.legal_actions().last().unwrap()
            } else {
                Action::PassPriority
            };
            act(&mut g, a);
        }
        assert!(
            g.legal_actions().contains(&Action::Cast(bolt)),
            "{:?}",
            g.players[0].pool
        );
        cast(&mut g, bolt);
        run(&mut g, pick_player(n - 1));
        assert_eq!(g.players[0].life, 39, "one life for the mana");
        assert!(g.obj(islet).tapped);
        let path = hand(&mut g, 0, "Riverglide Pathway // Lavaglide Pathway");
        assert!(g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::PlayLand(x) if *x == path)));
    }
}

#[test]
fn mystical_dispute_costs_two_less_against_a_blue_spell() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let opt = hand(&mut g, n - 1, "Opt");
        let dispute = hand(&mut g, 0, "Mystical Dispute");
        // The opponent's Opt on the stack, then player 0 answers with one Island.
        g.active = n - 1;
        g.pending = Pending::Priority(n - 1);
        act(&mut g, Action::Cast(opt));
        run_targets_only(&mut g);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        only_lands(&mut g, 0, &["Island"]);
        assert!(
            g.legal_actions().contains(&Action::Cast(dispute)),
            "{{U}} against a blue spell"
        );
        act(&mut g, Action::Cast(dispute));
        run(&mut g, pick_target(opt));
        assert_eq!(
            g.obj(opt).zone,
            Zone::Graveyard,
            "countered: its controller can't pay {{3}}?"
        );
    }
}

#[test]
fn magic_damper_pumps_hexproofs_and_untaps() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[bears.0 as usize].tapped = true;
        let damper = hand(&mut g, 0, "Magic Damper");
        cast(&mut g, damper);
        run(&mut g, pick_target(bears));
        assert_eq!(g.power(bears), 3);
        assert!(g.keywords(bears).has(Keywords::HEXPROOF));
        assert!(!g.obj(bears).tapped);
    }
}

#[test]
fn temur_battle_rage_adds_trample_with_ferocious() {
    for n in [2, 4] {
        for big in [false, true] {
            let mut g = game_n(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            if big {
                put(&mut g, 0, "Colossal Dreadmaw");
            }
            let rage = hand(&mut g, 0, "Temur Battle Rage");
            cast(&mut g, rage);
            run(&mut g, pick_target(bears));
            assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
            assert_eq!(g.keywords(bears).has(Keywords::TRAMPLE), big);
        }
    }
}

#[test]
fn thran_quarry_goes_without_creatures() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let quarry = put(&mut g, 0, "Thran Quarry");
        advance(&mut g, |g| g.step == Step::Cleanup);
        assert_eq!(g.obj(quarry).zone, Zone::Graveyard);
        let mut g = game_n(n);
        let quarry = put(&mut g, 0, "Thran Quarry");
        put(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| g.step == Step::Cleanup);
        assert_eq!(g.obj(quarry).zone, Zone::Battlefield);
    }
}

#[test]
fn sokenzan_channels_two_hasty_spirits() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let sok = hand(&mut g, 0, "Sokenzan, Crucible of Defiance");
        act(&mut g, Action::Activate(sok, 0));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Spirit"), 2);
        let spirit = g
            .battlefield
            .iter()
            .copied()
            .find(|&x| g.def_of(x).name == "Spirit")
            .unwrap();
        assert!(g.keywords(spirit).has(Keywords::HASTE));
    }
}

#[test]
fn tolarian_winds_and_whirlpools_refill_the_hand() {
    for n in [2, 4] {
        let mut g = game_n(n);
        for _ in 0..3 {
            hand(&mut g, 0, "Opt");
        }
        let winds = hand(&mut g, 0, "Tolarian Winds");
        let before = g.players[0].hand.len() - 1;
        let grave = g.players[0].graveyard.len();
        cast(&mut g, winds);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before);
        assert_eq!(g.players[0].graveyard.len(), grave + before + 1);

        let rider = hand(&mut g, 0, "Whirlpool Rider");
        let before = g.players[0].hand.len() - 1;
        cast(&mut g, rider);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before);

        let warrior = put(&mut g, 0, "Whirlpool Warrior");
        let hands: Vec<usize> = (0..n).map(|q| g.players[q].hand.len()).collect();
        act(&mut g, Action::Activate(warrior, 0));
        settle(&mut g);
        assert_eq!((0..n).map(|q| g.players[q].hand.len()).collect::<Vec<_>>(), hands);
        assert_eq!(g.obj(warrior).zone, Zone::Graveyard);
    }
}

#[test]
fn kiri_onna_bounces_and_returns_on_spirit_spells() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let kiri = hand(&mut g, 0, "Kiri-Onna");
        cast(&mut g, kiri);
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).zone, Zone::Hand);
        assert_eq!(g.obj(kiri).zone, Zone::Battlefield);
    }
}

#[test]
fn every_round_ten_card_of_lane_pa_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R10_PA_SCRIPTED {
        supported(name);
        assert!(cid(name) >= set("CMD").unwrap().base, "{name} is a grown card");
    }
}

/// Answers targets in order from `picks` (each once), else the first legal answer.
fn picks(list: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut i = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(&t) = list.get(i) {
            if l.contains(&Action::Target(t)) {
                i += 1;
                return Action::Target(t);
            }
        }
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        l[0]
    }
}

#[test]
fn banishing_knack_and_retraction_helix_grant_a_bounce_ability() {
    for name in ["Banishing Knack", "Retraction Helix"] {
        for n in [2, 4] {
            let mut g = game_n(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, n - 1, "Brainstone");
            let knack = hand(&mut g, 0, name);
            cast(&mut g, knack);
            run(&mut g, pick_target(bears));
            let a = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Activate(c, _) if *c == bears))
                .expect("the granted ability");
            act(&mut g, a);
            run(&mut g, pick_target(theirs));
            assert_eq!(g.obj(theirs).zone, Zone::Hand);
            assert!(g.obj(bears).tapped);
            // Gone next turn.
            advance(&mut g, |g| g.turn > 3 && g.step == Step::Main1);
            g.objects[bears.0 as usize].tapped = false;
            g.active = 0;
            g.pending = Pending::Priority(0);
            assert!(!g
                .legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Activate(c, _) if *c == bears)));
        }
    }
}

#[test]
fn baral_discounts_and_loots_when_a_counter_lands() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Baral, Chief of Compliance");
        let opt = hand(&mut g, n - 1, "Opt");
        let dispute = hand(&mut g, 0, "Mystical Dispute");
        g.active = n - 1;
        g.pending = Pending::Priority(n - 1);
        only_lands(&mut g, n - 1, &["Island"]);
        act(&mut g, Action::Cast(opt));
        run_targets_only(&mut g);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let grave = g.players[0].graveyard.len();
        let hand_before = g.players[0].hand.len();
        act(&mut g, Action::Cast(dispute));
        run(&mut g, picks(vec![Target::Object(opt)]));
        assert_eq!(g.obj(opt).zone, Zone::Graveyard);
        assert_eq!(
            g.players[0].hand.len(),
            hand_before - 1,
            "drew one, discarded one"
        );
        assert_eq!(g.players[0].graveyard.len(), grave + 2, "Dispute and the discard");
    }
}

#[test]
fn barrin_sacrifices_any_permanent_to_bounce() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let barrin = put(&mut g, 0, "Barrin, Master Wizard");
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let land = g.permanents(0).find(|&x| g.def_of(x).name == "Plains").unwrap();
        let a = Action::ActivateWith(barrin, 0, land);
        assert!(g.legal_actions().contains(&a), "a land can be sacrificed");
        act(&mut g, a);
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).zone, Zone::Hand);
        assert_eq!(g.obj(land).zone, Zone::Graveyard);
    }
}

#[test]
fn cavalcade_of_calamity_pings_for_small_attackers() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Cavalcade of Calamity");
        let beetle = put(&mut g, 0, "Bond Beetle");
        attack_to_end(&mut g, beetle);
        let total: i32 = life(&g)[1..].iter().sum();
        assert_eq!(total, 40 * (n as i32 - 1) - 1);
    }
}

#[test]
fn crackle_with_power_deals_five_x_to_up_to_x_targets() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let crackle = hand(&mut g, 0, "Crackle with Power");
        act(&mut g, Action::CastX(crackle, 2));
        let mut f = picks(vec![Target::Player(n - 1), Target::Object(bears)]);
        run(&mut g, |g: &Game| {
            let a = f(g);
            if let Action::Target(t) = a {
                if t != Target::Player(n - 1) && t != Target::Object(bears) {
                    panic!("a third target offered: {:?}", g.legal_actions());
                }
            }
            a
        });
        assert_eq!(g.players[n - 1].life, 30);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        let total: i32 = life(&g).iter().sum();
        assert_eq!(total, 40 * n as i32 - 10, "no third target");
    }
}

#[test]
fn expansion_copies_a_small_spell_and_explosion_scales_with_x() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let scour = hand(&mut g, 0, "Thought Scour");
        let exp = hand(&mut g, 0, "Expansion // Explosion");
        let h = g.players[0].hand.len();
        cast(&mut g, scour);
        run_targets_only(&mut g);
        cast(&mut g, exp);
        run_targets_only(&mut g);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h, "two cast, two drawn");

        let exp = hand(&mut g, 0, "Expansion // Explosion");
        let h = g.players[0].hand.len();
        act(&mut g, Action::CastOmen(exp));
        let mut targets = picks(vec![Target::Player(n - 1), Target::Player(0)]);
        run(&mut g, |g: &Game| {
            if matches!(g.decision, Some(Decision::ChooseCastX { .. })) {
                return Action::Amount(3);
            }
            targets(g)
        });
        assert_eq!(g.players[n - 1].life, 37);
        assert_eq!(g.players[0].hand.len(), h - 1 + 3);
    }
}

#[test]
fn generous_patron_supports_and_draws_for_others_counters() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let patron = hand(&mut g, 0, "Generous Patron");
        let h = g.players[0].hand.len();
        cast(&mut g, patron);
        run(&mut g, picks(vec![Target::Object(theirs), Target::Object(mine)]));
        assert_eq!((g.power(mine), g.power(theirs)), (3, 3));
        assert_eq!(
            g.players[0].hand.len(),
            h - 1 + 1,
            "one draw: one creature you don't control"
        );
    }
}

#[test]
fn izzet_charm_modes() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let charm = hand(&mut g, 0, "Izzet Charm");
        act(&mut g, Action::CastModal(charm, 1));
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        let charm = hand(&mut g, 0, "Izzet Charm");
        let h = g.players[0].hand.len();
        act(&mut g, Action::CastModal(charm, 2));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h - 1);
    }
}

#[test]
fn past_in_flames_gives_flashback_to_instants_and_sorceries() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let scour = graveyard(&mut g, 0, "Thought Scour");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let flames = hand(&mut g, 0, "Past in Flames");
        cast(&mut g, flames);
        settle(&mut g);
        let l = g.legal_actions();
        assert!(l.contains(&Action::CastFlashback(scour)));
        assert!(!l.contains(&Action::CastFlashback(bears)));
        act(&mut g, Action::CastFlashback(scour));
        settle(&mut g);
        assert_eq!(g.obj(scour).zone, Zone::Exile);
        assert!(
            g.legal_actions().contains(&Action::CastFlashback(flames)),
            "its own flashback"
        );
    }
}

#[test]
fn phyrexian_revoker_stops_the_named_cards_abilities() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let stone = put(&mut g, n - 1, "Brainstone");
        let revoker = hand(&mut g, 0, "Phyrexian Revoker");
        cast(&mut g, revoker);
        run(&mut g, pick_target(stone));
        g.active = n - 1;
        g.pending = Pending::Priority(n - 1);
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(c, _) if *c == stone)));
        // Gone with the Revoker.
        g.active = 0;
        g.pending = Pending::Priority(0);
        let bolt = hand(&mut g, 0, "Izzet Charm");
        act(&mut g, Action::CastModal(bolt, 1));
        run(&mut g, pick_target(revoker));
        assert_eq!(g.obj(revoker).zone, Zone::Graveyard);
        g.active = n - 1;
        g.pending = Pending::Priority(n - 1);
        assert!(g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(c, _) if *c == stone)));
    }
}

#[test]
fn prismari_charm_pings_one_or_two_targets() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let beetle = put(&mut g, n - 1, "Bond Beetle");
        let charm = hand(&mut g, 0, "Prismari Charm");
        act(&mut g, Action::CastModal(charm, 1));
        run(&mut g, picks(vec![Target::Player(n - 1), Target::Object(beetle)]));
        assert_eq!(g.players[n - 1].life, 39);
        assert_eq!(g.obj(beetle).zone, Zone::Graveyard);
        let charm = hand(&mut g, 0, "Prismari Charm");
        let h = g.players[0].hand.len();
        act(&mut g, Action::CastModal(charm, 0));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h, "cast one, drew one");
    }
}

#[test]
fn prismari_command_does_two_things() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let stone = put(&mut g, n - 1, "Brainstone");
        let cmd = hand(&mut g, 0, "Prismari Command");
        // Mode 1: damage, then a Treasure.
        act(&mut g, Action::CastModal(cmd, 1));
        run(&mut g, picks(vec![Target::Object(bears), Target::Player(0)]));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Treasure"), 1);
        // Mode 4: loot two, then destroy an artifact.
        let cmd = hand(&mut g, 0, "Prismari Command");
        let h = g.players[0].hand.len();
        act(&mut g, Action::CastModal(cmd, 4));
        run(&mut g, picks(vec![Target::Player(0), Target::Object(stone)]));
        assert_eq!(g.obj(stone).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), h - 1);
    }
}

#[test]
fn prismari_the_inspiration_gives_storm() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Prismari, the Inspiration");
        let h = g.players[0].hand.len();
        for _ in 0..2 {
            let scour = hand(&mut g, 0, "Thought Scour");
            cast(&mut g, scour);
            run(&mut g, pick_player(0));
        }
        // Two Scours (2 added, 2 cast), drawing 1 + (1 + one storm copy).
        assert_eq!(g.players[0].hand.len(), h + 3);
    }
}

#[test]
fn ral_crackling_wit_grows_makes_otters_and_gives_a_storm_emblem() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let ral = put(&mut g, 0, "Ral, Crackling Wit");
        g.objects[ral.0 as usize].loyalty = 4;
        let scour = hand(&mut g, 0, "Thought Scour");
        cast(&mut g, scour);
        settle(&mut g);
        assert_eq!(g.obj(ral).loyalty, 5);
        act(&mut g, Action::Loyalty(ral, 0));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Otter"), 1);

        let mut g = game_n(n);
        let ral = put(&mut g, 0, "Ral, Crackling Wit");
        g.objects[ral.0 as usize].loyalty = 10;
        act(&mut g, Action::Loyalty(ral, 2));
        settle(&mut g);
        assert_eq!(g.obj(ral).zone, Zone::Graveyard);
        let h = g.players[0].hand.len();
        for _ in 0..2 {
            let scour = hand(&mut g, 0, "Thought Scour");
            cast(&mut g, scour);
            run(&mut g, pick_player(0));
        }
        assert_eq!(
            g.players[0].hand.len(),
            h + 3,
            "the emblem's storm copies the second"
        );
    }
}

#[test]
fn samut_gives_instants_and_sorceries_split_second() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Samut, Tyrant of Naktamun");
        let opt = hand(&mut g, n - 1, "Opt");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast(&mut g, scour);
        run_targets_only(&mut g);
        while g.pending != Pending::Priority(n - 1) {
            act(&mut g, Action::PassPriority);
        }
        assert!(!g.legal_actions().contains(&Action::Cast(opt)));
    }
}

#[test]
fn shark_typhoon_makes_sharks_on_casts_and_cycling() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Shark Typhoon");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast(&mut g, scour);
        settle(&mut g);
        let shark = g
            .permanents(0)
            .find(|&x| g.is_token(x) && g.def_of(x).name == "Shark")
            .expect("a Shark");
        assert_eq!((g.power(shark), g.toughness(shark)), (1, 1));
        assert!(g.keywords(shark).has(Keywords::FLYING));

        let typhoon = hand(&mut g, 0, "Shark Typhoon");
        let a = Action::ActivateX {
            id: typhoon,
            n: 0,
            victim: None,
            x: 3,
        };
        assert!(g.legal_actions().contains(&a), "{:?}", g.legal_actions());
        let h = g.players[0].hand.len();
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), h, "cycled one, drew one");
        let big = g
            .permanents(0)
            .find(|&x| g.is_token(x) && g.def_of(x).name == "Shark" && x != shark)
            .expect("the cycling Shark");
        assert_eq!(g.power(big), 3);
    }
}

#[test]
fn sigil_of_sleep_bounces_a_creature_of_the_damaged_player() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let sigil = hand(&mut g, 0, "Sigil of Sleep");
        cast(&mut g, sigil);
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(sigil).zone, Zone::Battlefield);
        attack_to_end(&mut g, bears);
        assert_eq!(g.players[1].life, 38);
        assert_eq!(g.obj(theirs).zone, Zone::Hand);
    }
}

#[test]
fn slithermuse_evoked_draws_up_to_an_opponents_hand() {
    for n in [2, 4] {
        let mut g = game_n(n);
        for q in 1..n {
            while g.players[q].hand.len() < 12 {
                hand(&mut g, q, "Plains");
            }
        }
        let muse = hand(&mut g, 0, "Slithermuse");
        act(&mut g, Action::CastAlternative(muse));
        settle(&mut g);
        assert_eq!(g.obj(muse).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), 12);
    }
}

#[test]
fn sokka_pumps_allies_and_makes_more() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let sokka = put(&mut g, 0, "Sokka, Tenacious Tactician");
        assert!(g.keywords(sokka).has(Keywords::MENACE));
        let scour = hand(&mut g, 0, "Thought Scour");
        cast(&mut g, scour);
        settle(&mut g);
        assert_eq!(g.power(sokka), 4);
        let ally = g
            .permanents(0)
            .find(|&x| g.is_token(x) && g.def_of(x).name == "Ally")
            .expect("an Ally");
        assert!(g.keywords(ally).has(Keywords::MENACE));
        let scour = hand(&mut g, 0, "Thought Scour");
        cast(&mut g, scour);
        settle(&mut g);
        assert_eq!(g.power(ally), 2, "prowess");
    }
}

#[test]
fn verity_circle_draws_when_an_opponents_creature_is_tapped() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let circle = put(&mut g, 0, "Verity Circle");
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let h = g.players[0].hand.len();
        act(&mut g, Action::Activate(circle, 0));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            for a in [Action::Target(Target::Object(bears)), Action::Yes] {
                if l.contains(&a) {
                    return a;
                }
            }
            l[0]
        });
        assert!(g.obj(bears).tapped);
        assert_eq!(g.players[0].hand.len(), h + 1);
    }
}

#[test]
fn vexing_shusher_makes_spells_uncounterable() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let shusher = put(&mut g, 0, "Vexing Shusher");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast(&mut g, scour);
        run_targets_only(&mut g);
        act(&mut g, Action::Activate(shusher, 0));
        run_targets_only(&mut g);
        // The ability resolves; the Scour stays.
        act(&mut g, Action::PassPriority);
        while g.items.len() > 1 {
            act(&mut g, Action::PassPriority);
        }
        assert!(g.obj(scour).cast_uncounterable);
        let dispute = hand(&mut g, n - 1, "Mystical Dispute");
        while g.pending != Pending::Priority(n - 1) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(dispute));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Object(scour))) {
                Action::Target(Target::Object(scour))
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(scour).zone, Zone::Graveyard, "resolved");
    }
}

#[test]
fn veyran_doubles_cast_triggers() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let veyran = put(&mut g, 0, "Veyran, Voice of Duality");
        put(&mut g, 0, "Guttersnipe");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast(&mut g, scour);
        settle(&mut g);
        assert_eq!(g.players[n - 1].life, 36, "Guttersnipe twice");
        assert_eq!(g.power(veyran), 4, "magecraft twice");
    }
}

#[test]
fn wall_of_roots_makes_green_once_each_turn() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let wall = put(&mut g, 0, "Wall of Roots");
        assert!(g.legal_actions().contains(&Action::Activate(wall, 0)));
        act(&mut g, Action::Activate(wall, 0));
        settle(&mut g);
        assert_eq!(g.toughness(wall), 4);
        assert!(!g.legal_actions().contains(&Action::Activate(wall, 0)));
    }
}
