//! pool-grow round 1, lane PA: cards grown into the CMD pool (assets/CMD_oracle_ext.json). Engine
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

#[test]
fn every_round_one_card_of_lane_pa_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R1_PA_SCRIPTED {
        supported(name);
        assert!(cid(name) >= set("CMD").unwrap().base, "{name} is a grown card");
    }
}

#[test]
fn glorious_anthem_pumps_only_your_creatures() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Glorious Anthem");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        assert_eq!((g.power(mine), g.toughness(mine)), (3, 3));
        assert_eq!((g.power(theirs), g.toughness(theirs)), (2, 2));
    }
}

#[test]
fn krark_clan_ironworks_sacrifices_an_artifact_for_two_colorless() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let kci = put(&mut g, 0, "Krark-Clan Ironworks");
        let thopter = put(&mut g, 0, "Ornithopter");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let l = g.legal_actions();
        assert!(l.contains(&Action::ActivateWith(kci, 0, thopter)), "{l:?}");
        assert!(
            !l.contains(&Action::ActivateWith(kci, 0, bears)),
            "only artifacts"
        );
        act(&mut g, Action::ActivateWith(kci, 0, thopter));
        assert!(graveyard_has(&g, 0, "Ornithopter"));
        let colorless: usize = g.players[0].pool.iter().filter(|m| m.colorless).count();
        assert_eq!(colorless, 2, "{:?}", g.players[0].pool);
    }
}

#[test]
fn chatter_of_the_squirrel_makes_a_squirrel_then_flashes_back_for_another() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Chatter of the Squirrel");
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Squirrel"), 1);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        act(&mut g, Action::CastFlashback(c));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Squirrel"), 2);
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
}

#[test]
fn dream_fracture_counters_and_both_players_draw() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let fracture = hand(&mut g, 1, "Dream Fracture");
        for _ in 0..3 {
            top(&mut g, 0, "Plains");
            top(&mut g, 1, "Plains");
        }
        let (h0, h1) = (g.players[0].hand.len(), g.players[1].hand.len());
        act(&mut g, Action::Cast(bears));
        assert!(matches!(g.pending, Pending::Priority(0)));
        act(&mut g, Action::PassPriority);
        assert!(matches!(g.pending, Pending::Priority(1)), "{:?}", g.pending);
        act(&mut g, Action::Cast(fracture));
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let l = g.legal_actions();
            let t = l
                .iter()
                .copied()
                .find(|a| matches!(a, Action::Target(Target::Object(x)) if *x == bears))
                .unwrap_or_else(|| panic!("{l:?}"));
            act(&mut g, t);
        }
        settle(&mut g);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "countered");
        assert_eq!(g.players[0].hand.len(), h0 - 1 + 1, "the spell's controller drew");
        assert_eq!(g.players[1].hand.len(), h1 - 1 + 1, "and so did Dream Fracture's");
    }
}

#[test]
fn misthollow_griffin_is_cast_from_exile() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let griffin = g.add_card(0, cid("Misthollow Griffin"), Zone::Exile);
        assert!(g.legal_actions().contains(&Action::Cast(griffin)));
        act(&mut g, Action::Cast(griffin));
        settle(&mut g);
        assert_eq!(g.obj(griffin).zone, Zone::Battlefield);
        assert!(g.keywords(griffin).has(Keywords::FLYING));
    }
}

#[test]
fn patchwork_banner_pumps_the_chosen_type_and_makes_any_color() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let banner = put(&mut g, 0, "Patchwork Banner");
        g.objects[banner.0 as usize].chosen_type = Some("Bear".into());
        let bears = put(&mut g, 0, "Grizzly Bears");
        let thopter = put(&mut g, 0, "Ornithopter");
        assert_eq!(g.power(bears), 3);
        assert_eq!(g.power(thopter), 0);
        assert!(g.def_of(banner).mana.is_some_and(|m| m.colors == [true; 5]));
    }
}

#[test]
fn hobbit_hole_fetches_a_tapped_basic_and_halflingcycles() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let hole = put(&mut g, 0, "Hobbit Hole");
        let forest = top(&mut g, 0, "Forest");
        act(&mut g, Action::Activate(hole, 0));
        run(&mut g, |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| *a == Action::Pick(forest))
                .unwrap_or(l[0])
        });
        assert_eq!(g.obj(hole).zone, Zone::Graveyard);
        assert_eq!(g.obj(forest).zone, Zone::Battlefield);
        assert!(g.obj(forest).tapped);

        let mut g = game_n(n);
        let hole = hand(&mut g, 0, "Hobbit Hole");
        let halfling = top(&mut g, 0, "Delighted Halfling");
        act(&mut g, Action::Activate(hole, 1));
        run(&mut g, |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| *a == Action::Pick(halfling))
                .unwrap_or(l[0])
        });
        assert_eq!(g.obj(hole).zone, Zone::Graveyard);
        assert_eq!(g.obj(halfling).zone, Zone::Hand);
    }
}

#[test]
fn alchemists_refuge_gives_its_controller_flash_this_turn() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let refuge = put(&mut g, 0, "Alchemist's Refuge");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        run_targets_only(&mut g);
        assert!(!g.items.is_empty(), "Lightning Bolt is on the stack");
        assert!(!g.legal_actions().contains(&Action::Cast(bears)), "no flash yet");
        act(&mut g, Action::Activate(refuge, 0)); // the {C} mana ability isn't in the list
                                                  // Every player passes: the Refuge's ability resolves, Lightning Bolt waits.
        while g.items.len() > 1 {
            act(&mut g, Action::PassPriority);
        }
        assert!(matches!(g.pending, Pending::Priority(0)), "{:?}", g.pending);
        assert!(g.legal_actions().contains(&Action::Cast(bears)), "flash now");
        // The other players don't get it.
        assert!(!g.lppa.flash_turns.iter().any(|&(p, _)| p != 0));
    }
}

/// Answers targets (the first legal one) without passing priority.
fn run_targets_only(g: &mut Game) {
    while matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        act(g, first(g));
    }
}

#[test]
fn hangarback_walker_grows_and_leaves_a_thopter_per_counter() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let w = hand(&mut g, 0, "Hangarback Walker");
        act(&mut g, Action::CastX(w, 2));
        settle(&mut g);
        assert_eq!(g.obj(w).counters, 2);
        g.objects[w.0 as usize].since_turn = 0; // past summoning sickness, for {T}
        act(&mut g, Action::Activate(w, 0));
        settle(&mut g);
        assert_eq!(g.obj(w).counters, 3);
        g.move_card(w, Zone::Graveyard);
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Thopter"), 3);
    }
}

#[test]
fn evolution_witness_adapts_and_returns_a_permanent_card() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let w = put(&mut g, 0, "Evolution Witness");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        graveyard(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Activate(w, 0));
        settle(&mut g);
        assert_eq!(g.obj(w).counters, 2);
        assert_eq!(g.obj(ring).zone, Zone::Hand, "a permanent card came back");
        // Adapt again with counters already on it: nothing is put on it, nothing returns.
        let ring2 = graveyard(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Activate(w, 0));
        settle(&mut g);
        assert_eq!(g.obj(w).counters, 2);
        assert_eq!(g.obj(ring2).zone, Zone::Graveyard);
    }
}

#[test]
fn nin_deals_x_and_the_creatures_controller_draws_x() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let nin = put(&mut g, 0, "Nin, the Pain Artist");
        let opp = n - 1;
        let victim = put(&mut g, opp, "Grizzly Bears");
        for _ in 0..3 {
            top(&mut g, opp, "Plains");
        }
        let h = g.players[opp].hand.len();
        act(
            &mut g,
            Action::ActivateX {
                id: nin,
                n: 0,
                victim: None,
                x: 2,
            },
        );
        run(&mut g, |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| *a == Action::Target(Target::Object(victim)))
                .unwrap_or(l[0])
        });
        assert_eq!(g.obj(victim).zone, Zone::Graveyard);
        assert_eq!(g.players[opp].hand.len(), h + 2);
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

#[test]
fn kolaghans_command_offers_every_pair_and_does_both() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let opp = n - 1;
        let cmd = hand(&mut g, 0, "Kolaghan's Command");
        let ring = put(&mut g, opp, "Sol Ring");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let modes: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::CastModal(c, _) if *c == cmd))
            .collect();
        assert_eq!(modes.len(), 6, "four modes, choose two");
        // Mode pair (0, 2): return a creature card, destroy an artifact.
        act(&mut g, Action::CastModal(cmd, 1));
        let mut picks = vec![bears, ring].into_iter();
        let mut next = picks.next();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if let Some(x) = next {
                if let Some(a) = l
                    .iter()
                    .copied()
                    .find(|a| *a == Action::Target(Target::Object(x)))
                {
                    next = picks.next();
                    return a;
                }
            }
            l[0]
        });
        assert_eq!(g.obj(bears).zone, Zone::Hand);
        assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    }
}

#[test]
fn dockside_extortionist_counts_every_opponents_artifacts_and_enchantments() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = token_defs();
        for q in 1..n {
            put(&mut g, q, "Sol Ring");
            put(&mut g, q, "Anthem of Champions");
        }
        put(&mut g, 0, "Sol Ring"); // yours don't count
        let d = hand(&mut g, 0, "Dockside Extortionist");
        act(&mut g, Action::Cast(d));
        settle(&mut g);
        let treasures = g.permanents(0).filter(|&x| g.obj(x).def == t.treasure).count();
        assert_eq!(treasures, 2 * (n - 1));
    }
}

#[test]
fn acolyte_hybrid_destroys_an_artifact_and_its_controller_draws() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let opp = n - 1;
        let a = put(&mut g, 0, "Acolyte Hybrid");
        let ring = put(&mut g, opp, "Sol Ring");
        top(&mut g, opp, "Plains");
        let h = g.players[opp].hand.len();
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let l = g.legal_actions();
        let attack = l
            .iter()
            .copied()
            .find(|x| {
                matches!(x, Action::Attack(c) if *c == a)
                    || matches!(x, Action::AttackPlayer(c, q) if *c == a && *q == opp)
            })
            .unwrap_or_else(|| panic!("{l:?}"));
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        run(&mut g, pick_target(ring));
        assert_eq!(g.obj(ring).zone, Zone::Graveyard);
        assert_eq!(g.players[opp].hand.len(), h + 1, "its controller drew");
    }
}

#[test]
fn goldlust_triad_makes_a_treasure_when_it_connects() {
    let mut g = game2();
    let t = token_defs();
    let triad = put(&mut g, 0, "Goldlust Triad");
    assert!(g.keywords(triad).has(Keywords::FLYING));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(triad));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::End);
    let treasures = g.permanents(0).filter(|&x| g.obj(x).def == t.treasure).count();
    assert_eq!(treasures, 1);
    assert_eq!(g.players[1].life, 40 - 4);
}

#[test]
fn juri_grows_on_sacrifices_and_hits_any_target_when_it_dies() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let opp = n - 1;
        let juri = put(&mut g, 0, "Juri, Master of the Revue");
        let altar = put(&mut g, 0, "Ashnod's Altar");
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::ActivateWith(altar, 0, bears));
        settle(&mut g);
        assert_eq!(g.obj(juri).counters, 1);
        assert_eq!(g.power(juri), 2);
        let life = g.players[opp].life;
        act(&mut g, Action::ActivateWith(altar, 0, juri));
        run(&mut g, |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| *a == Action::Target(Target::Player(opp)))
                .unwrap_or(l[0])
        });
        assert_eq!(g.players[opp].life, life - 2, "its last known power");
    }
}

#[test]
fn enduring_innocence_draws_once_a_turn_and_comes_back_as_an_enchantment() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let e = put(&mut g, 0, "Enduring Innocence");
        assert!(g.keywords(e).has(Keywords::LIFELINK));
        for _ in 0..3 {
            top(&mut g, 0, "Plains");
        }
        let h = g.players[0].hand.len();
        for _ in 0..2 {
            let lions = hand(&mut g, 0, "Savannah Lions");
            act(&mut g, Action::Cast(lions));
            settle(&mut g);
        }
        assert_eq!(
            g.players[0].hand.len(),
            h + 1,
            "two put in hand and cast, one drawn (once each turn)"
        );
        g.move_card(e, Zone::Graveyard);
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(g.obj(e).zone, Zone::Battlefield);
        assert!(!g.types_of(e).creature && g.types_of(e).enchantment);
    }
}

#[test]
fn necklace_of_girion_counts_green_spells_and_forests() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let necklace = put(&mut g, 0, "Necklace of Girion");
        assert!(g.def_of(necklace).mana.is_some());
        let bears = put(&mut g, 0, "Grizzly Bears");
        let growth = hand(&mut g, 0, "Giant Growth");
        act(&mut g, Action::Cast(growth));
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).counters, 1, "a green spell");
        let forest = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(forest));
        run(&mut g, pick_target(bears));
        assert_eq!(g.obj(bears).counters, 2, "a Forest");
        // Another player's Forest doesn't.
        let theirs = g.add_card(n - 1, cid("Forest"), Zone::Hand);
        g.move_card(theirs, Zone::Battlefield);
        settle(&mut g);
        assert_eq!(g.obj(bears).counters, 2);
    }
}

#[test]
fn magda_pumps_dwarves_makes_treasure_on_taps_and_tutors_for_five() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = token_defs();
        let magda = put(&mut g, 0, "Magda, Brazen Outlaw");
        let dwarf = put(&mut g, 0, "Axgard Cavalry");
        let theirs = put(&mut g, n - 1, "Axgard Cavalry");
        assert_eq!((g.power(dwarf), g.toughness(dwarf)), (3, 2));
        assert_eq!(g.power(magda), 2, "other Dwarves");
        assert_eq!(g.power(theirs), 2);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let l = g.legal_actions();
        let attack = l
            .iter()
            .copied()
            .find(|x| {
                matches!(x, Action::Attack(c) if *c == dwarf)
                    || matches!(x, Action::AttackPlayer(c, _) if *c == dwarf)
            })
            .unwrap_or_else(|| panic!("{l:?}"));
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        let treasures: Vec<ObjId> = g.permanents(0).filter(|&x| g.obj(x).def == t.treasure).collect();
        assert_eq!(treasures.len(), 1, "a Dwarf became tapped");

        // Five Treasures: an artifact or Dragon card onto the battlefield.
        let mut g = game_n(n);
        let magda = put(&mut g, 0, "Magda, Brazen Outlaw");
        let mut ts = Vec::new();
        for _ in 0..5 {
            ts.push(g.add_card(0, t.treasure, Zone::Battlefield));
        }
        let dragon = top(&mut g, 0, "Shivan Dragon");
        act(&mut g, Action::ActivateWith(magda, 0, ts[0]));
        run(&mut g, pick_target(dragon));
        assert!(
            ts.iter().all(|&x| g.obj(x).zone != Zone::Battlefield),
            "five sacrificed"
        );
        assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    }
}

#[test]
fn chandras_ignition_hits_every_other_creature_and_each_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let dragon = put(&mut g, 0, "Shivan Dragon");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let ignition = hand(&mut g, 0, "Chandra's Ignition");
        act(&mut g, Action::Cast(ignition));
        run(&mut g, pick_target(dragon));
        assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
        assert_eq!(
            g.obj(mine).zone,
            Zone::Graveyard,
            "each other creature, yours too"
        );
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        assert_eq!(g.players[0].life, 40);
        for q in 1..n {
            assert_eq!(g.players[q].life, 35, "each opponent");
        }
    }
}

#[test]
fn aether_vial_puts_a_creature_with_mana_value_equal_to_its_counters() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let vial = put(&mut g, 0, "Aether Vial");
        g.objects[vial.0 as usize].kind_counters = 2;
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let dragon = hand(&mut g, 0, "Shivan Dragon");
        act(&mut g, Action::Activate(vial, 0));
        advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        let l = g.legal_actions();
        assert!(
            l.contains(&Action::Pick(bears)) && !l.contains(&Action::Pick(dragon)),
            "{l:?}"
        );
        assert!(l.contains(&Action::No));
        act(&mut g, Action::Pick(bears));
        settle(&mut g);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_eq!(g.obj(dragon).zone, Zone::Hand);
        assert!(g.lppa.vial_mv.is_none());
        // No creature card of that mana value: nothing is asked.
        let mut g = game_n(n);
        let vial = put(&mut g, 0, "Aether Vial");
        g.objects[vial.0 as usize].kind_counters = 1;
        hand(&mut g, 0, "Shivan Dragon");
        act(&mut g, Action::Activate(vial, 0));
        settle(&mut g);
        assert!(g.lppa.vial_mv.is_none());
    }
}

#[test]
fn leaders_talent_levels_up_its_three_abilities() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let talent = put(&mut g, 0, "Leader's Talent");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        // Level 2, then 3 (sorcery speed, main phase).
        act(&mut g, Action::Activate(talent, 0));
        settle(&mut g);
        assert_eq!(g.class_level(talent), 2);
        // A creature with no counter leaves: no trigger at all (the intervening "if").
        g.move_card(lions, Zone::Graveyard);
        assert!(g.triggered.is_empty(), "{:?}", g.triggered);
        settle(&mut g);
        assert_eq!(g.players[0].life, 40);
        g.objects[bears.0 as usize].counters = 1;
        g.move_card(bears, Zone::Graveyard);
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(g.players[0].life, 42, "it had a counter");
        act(&mut g, Action::Activate(talent, 1));
        settle(&mut g);
        assert_eq!(g.class_level(talent), 3);
        let a = put(&mut g, 0, "Grizzly Bears");
        let opt = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Cast(opt));
        settle(&mut g);
        assert_eq!(
            g.obj(a).counters,
            1,
            "a spell cast: a counter on each creature you control"
        );
        // Level 1: whenever you attack, a counter on target attacking creature.
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let l = g.legal_actions();
        let attack = l
            .iter()
            .copied()
            .find(|x| {
                matches!(x, Action::Attack(c) if *c == a)
                    || matches!(x, Action::AttackPlayer(c, _) if *c == a)
            })
            .unwrap_or_else(|| panic!("{l:?}"));
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        run(&mut g, pick_target(a));
        assert_eq!(g.obj(a).counters, 2);
    }
}

#[test]
fn master_chef_gives_commanders_and_the_creatures_with_them_a_counter() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Master Chef");
        let bello = g.commanders[0].expect("a commander");
        act(&mut g, Action::Cast(bello));
        settle(&mut g);
        assert_eq!(g.obj(bello).zone, Zone::Battlefield);
        assert_eq!(g.obj(bello).counters, 1, "the commander enters with one");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        settle(&mut g);
        assert_eq!(
            g.obj(bears).counters,
            1,
            "other creatures you control enter with one"
        );
        let theirs = g.add_card(n - 1, cid("Grizzly Bears"), Zone::Hand);
        g.move_card(theirs, Zone::Battlefield);
        settle(&mut g);
        assert_eq!(g.obj(theirs).counters, 0);
    }
}

#[test]
fn krang_doubles_draw_triggers_including_its_own() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let krang = put(&mut g, 0, "Krang, the All-Powerful");
        for _ in 0..4 {
            top(&mut g, 0, "Plains");
        }
        g.draws_this_turn[0] = 0;
        let div = hand(&mut g, 0, "Divination");
        act(&mut g, Action::Cast(div));
        settle(&mut g);
        assert_eq!(
            g.obj(krang).counters,
            2,
            "its second-card trigger, an additional time"
        );
        // An opponent's second card this turn (Nin makes them draw): doubled again.
        let opp = n - 1;
        g.draws_this_turn[opp] = 1;
        top(&mut g, opp, "Plains");
        let nin = put(&mut g, 0, "Nin, the Pain Artist");
        let victim = put(&mut g, opp, "Grizzly Bears");
        act(
            &mut g,
            Action::ActivateX {
                id: nin,
                n: 0,
                victim: None,
                x: 1,
            },
        );
        run(&mut g, pick_target(victim));
        assert_eq!(g.draws_this_turn[opp], 2);
        assert_eq!(g.obj(krang).counters, 4);
    }
}

#[test]
fn kess_casts_one_instant_or_sorcery_from_the_graveyard_each_turn_then_exiles_it() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Kess, Dissident Mage");
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        let opt = graveyard(&mut g, 0, "Opt");
        let kess = |g: &Game, c: ObjId| {
            g.legal_actions()
                .contains(&Action::CastFromGraveyardAs(c, bolt_core::game::KESS_CAST))
        };
        assert!(kess(&g, bolt) && kess(&g, opt));
        let opp = n - 1;
        act(
            &mut g,
            Action::CastFromGraveyardAs(bolt, bolt_core::game::KESS_CAST),
        );
        run(&mut g, |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| *a == Action::Target(Target::Player(opp)))
                .unwrap_or(l[0])
        });
        assert_eq!(g.players[opp].life, 37);
        assert_eq!(g.obj(bolt).zone, Zone::Exile, "exiled instead");
        assert!(!kess(&g, opt), "once each turn");
        // Without Kess's permission the card goes to the graveyard as usual.
        let bolt2 = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt2));
        settle(&mut g);
        assert_eq!(g.obj(bolt2).zone, Zone::Graveyard);
    }
}

#[test]
fn magda_sees_a_dwarf_tapped_for_mana() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = token_defs();
        let magda = put(&mut g, 0, "Magda, Brazen Outlaw");
        put(&mut g, 0, "Enduring Vitality"); // creatures you control tap for any color
        let dwarf = put(&mut g, 0, "Axgard Cavalry");
        leave_untapped(&mut g, 0, 0); // the Dwarf is the only mana source left
        let opt = hand(&mut g, 0, "Opt");
        assert!(
            g.legal_actions().contains(&Action::Cast(opt)),
            "{:?}",
            g.legal_actions()
        );
        act(&mut g, Action::Cast(opt));
        let tapped = [dwarf, magda].iter().filter(|&&x| g.obj(x).tapped).count();
        assert_eq!(
            tapped, 1,
            "paid with one Dwarf (Magda is one too): {:?}",
            g.pending
        );
        settle(&mut g);
        let treasures = g.permanents(0).filter(|&x| g.obj(x).def == t.treasure).count();
        assert_eq!(treasures, 1);
    }
}
