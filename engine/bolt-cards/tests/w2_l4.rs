//! Cards push 2, lane L4. Scripts in src/scripts/w2_l4.rs. Helpers copied from tests/nl_na.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

#[test]
fn every_lane_w2_l4_card_is_supported() {
    // Parked (each needs a bolt-core piece): Marshal's Anthem (no ETB target count from kicks),
    // Goblin Lackey / Incandescent Soulstoke (no subtype-only put-from-hand), Profane Command (no
    // choose-two X modes), Mobilized District (no legendary-count activation discount), Angrath's
    // Marauders (no "source you control" doubler to any recipient), Perpetual Timepiece (no "any
    // number of target graveyard cards" shuffle), Echoing Truth / Sever the Bloodline (AndSameName
    // is enchantments or tokens only), Warmonger Hellkite (no "all creatures attack" static),
    // Harbinger of the Hunt (no "each other creature with flying" recipient), Thirst for Meaning
    // (discard-unless is creature-only), Soul's Majesty (no draw by a target's power), Avatar of
    // Woe (no graveyard-creature-count cost reduction), Goblin Grenade (no sacrifice-a-Goblin spell
    // cost), Hellrider / Niv-Mizzet, Dracogenius (no per-attacker defending player; damage-to-any-
    // player trigger), Treeshaker Chimera (no lure), Edgar, Charmed Groom (dies-return-transformed;
    // needs token "1/1 white and black Vampire creature token with lifelink"), Brimaz, King of
    // Oreskos (needs token "1/1 white Cat Soldier creature token with vigilance"), Aryel, Knight of
    // Windgrace (needs token "2/2 white Knight creature token with vigilance"; tap X Knights cost),
    // Reef Worm (needs tokens Fish 3/3 / Whale 6/6 / Kraken 9/9 with nested death triggers).
    // Second shift: Helm of Awakening (spell_discount_all is "spells you cast" only, no all-players
    // discount), Kazuul's Toll Collector (no "attach target Equipment to the source" effect), Nettle
    // Guard (no Valiant trigger), Fall of the Hammer (no target filter for "another" than slot 0's
    // object; slot 1 offers the same creature).
    // Glimmer Lens (no "equipped creature and at least one other creature attack" trigger), Might
    // of the Meek (no "+1/+0 if you control a Mouse" conditional pump recipe).
    for name in bolt_cards::scripts::W2_L4_SCRIPTED {
        supported(name);
    }
}

#[test]
fn sword_of_vengeance_gives_two_power_and_four_keywords() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let s = put(&mut g, 0, "Sword of Vengeance");
    attach(&mut g, s, b);
    assert_eq!((g.power(b), g.toughness(b)), (4, 2));
    let k = g.keywords(b);
    for kw in [
        Keywords::FIRST_STRIKE,
        Keywords::VIGILANCE,
        Keywords::TRAMPLE,
        Keywords::HASTE,
    ] {
        assert!(k.has(kw));
    }
}

#[test]
fn mogg_war_marshal_makes_a_goblin_on_entering_and_dying() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mogg War Marshal");
    cast_with(&mut g, m, first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 1);
    let m = named(&g, 0, "Mogg War Marshal")[0];
    murder(&mut g, m, first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
}

#[test]
fn goblin_motivator_gives_haste() {
    let mut g = game2();
    let m = put(&mut g, 0, "Goblin Motivator");
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn giant_adephage_copies_itself_on_combat_damage() {
    let mut g = game2();
    let a = put(&mut g, 0, "Giant Adephage");
    attack(&mut g, a, 1);
    assert_eq!(named(&g, 0, "Giant Adephage").len(), 2);
}

#[test]
fn reverse_engineer_draws_three() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Reverse Engineer");
    let before = g.players[0].hand.len();
    cast_with(&mut g, r, first);
    assert_eq!(g.players[0].hand.len(), before + 2);
    assert!(g.defs[cid("Reverse Engineer")].mana_ext.improvise);
}

#[test]
fn myr_retriever_and_junk_diver_return_another_artifact_card() {
    for name in ["Myr Retriever", "Junk Diver"] {
        let mut g = game2();
        let a = graveyard(&mut g, 0, "Sol Ring");
        let m = put(&mut g, 0, name);
        murder(&mut g, m, |g: &Game| {
            assert!(!object_targets(g).contains(&m), "another");
            first(g)
        });
        assert_eq!(g.obj(a).zone, Zone::Hand, "{name}");
        assert_eq!(g.obj(m).zone, Zone::Graveyard);
    }
}

#[test]
fn argentum_armor_pumps_and_destroys_a_permanent_on_attack() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let arm = put(&mut g, 0, "Argentum Armor");
    attach(&mut g, arm, b);
    assert_eq!((g.power(b), g.toughness(b)), (8, 8));
    let ring = put(&mut g, 1, "Sol Ring");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn jor_kadeen_needs_three_artifacts() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jor Kadeen, the Prevailer");
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Sol Ring");
    assert_eq!(g.power(b), 2);
    put(&mut g, 0, "Sol Ring");
    assert_eq!((g.power(b), g.toughness(b), g.power(j)), (5, 2, 8));
    assert!(g.keywords(j).has(Keywords::FIRST_STRIKE));
}

#[test]
fn skysovereign_shoots_on_entering_and_crews_three() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Skysovereign, Consul Flagship");
    cast_with(&mut g, s, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let s = named(&g, 0, "Skysovereign, Consul Flagship")[0];
    g.objects[s.0 as usize].since_turn = 0;
    let small = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(s, 0, small)),
        "power 2 can't crew 3"
    );
    let big = put(&mut g, 0, "Giant Adephage");
    act(&mut g, Action::ActivateWith(s, 0, big));
    settle(&mut g);
    assert!(g.types_of(s).creature);
}

#[test]
fn riddlesmith_loots_on_an_artifact_spell() {
    let mut g = game2();
    put(&mut g, 0, "Riddlesmith");
    let r = hand(&mut g, 0, "Sol Ring");
    hand(&mut g, 0, "Plains");
    let before = g.players[0].hand.len();
    cast_with(&mut g, r, yes_or_first);
    assert_eq!(g.players[0].hand.len(), before - 1, "cast, draw, discard");
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn coldsteel_heart_enters_tapped_making_the_chosen_color() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Coldsteel Heart");
    cast_with(&mut g, c, first);
    let c = named(&g, 0, "Coldsteel Heart")[0];
    assert!(g.obj(c).tapped);
    let def = &g.defs[cid("Coldsteel Heart")];
    assert!(def.choose_color && def.mana_of_chosen_color);
}

#[test]
fn audacity_pumps_and_draws_when_it_goes_to_the_graveyard() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Audacity");
    cast_with(&mut g, a, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    let before = g.players[0].hand.len();
    murder(&mut g, b, first);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn aether_tunnel_makes_it_unblockable() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Aether Tunnel");
    cast_with(&mut g, a, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
}

#[test]
fn goblin_sledder_sacrifices_a_goblin_to_pump() {
    let mut g = game2();
    let s = put(&mut g, 0, "Goblin Sledder");
    let b = put(&mut g, 0, "Grizzly Bears");
    let actions = g.legal_actions();
    let sac = actions
        .iter()
        .copied()
        .find(|a| {
            matches!(a, Action::ActivateWith(x, 0, y) if *x == s && *y == s) || *a == Action::Activate(s, 0)
        })
        .expect("Sledder can sacrifice itself");
    act(&mut g, sac);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
}

#[test]
fn memorial_to_glory_makes_two_soldiers() {
    let mut g = game2();
    let m = put(&mut g, 0, "Memorial to Glory");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 2);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn lord_of_the_unreal_pumps_illusions() {
    let mut g = game2();
    put(&mut g, 0, "Lord of the Unreal");
    let b = put(&mut g, 0, "Grizzly Bears");
    let i = put(&mut g, 0, "Palinchron");
    let o = put(&mut g, 1, "Palinchron");
    assert_eq!(g.power(b), 2);
    assert_eq!((g.power(i), g.toughness(i)), (5, 6));
    assert!(g.keywords(i).has(Keywords::HEXPROOF));
    assert_eq!(g.power(o), 4, "only Illusions you control");
}

#[test]
fn scion_of_calamity_destroys_the_damaged_players_artifact() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scion of Calamity");
    let ring = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Sol Ring");
    attack(&mut g, s, 1);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert_eq!(g.defs[cid("Scion of Calamity")].mana_ext.myriad, 1);
}

#[test]
fn turbulent_lands_enter_tapped_against_few_lands() {
    for name in ["Turbulent Wetlands", "Turbulent Crater"] {
        let mut g = game_with(2, 1);
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped, "{name}: opponents have five lands");
    }
}

#[test]
fn wall_of_limbs_grows_on_life_gain_and_drains_its_power() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wall of Limbs");
    let caves = hand(&mut g, 0, "Bloodfell Caves");
    act(&mut g, Action::PlayLand(caves));
    settle(&mut g);
    assert_eq!(g.power(w), 1);
    let before = life(&g);
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert_eq!(life(&g)[1], before[1] - 1);
}

#[test]
fn dawn_charm_prevents_combat_damage_or_counters_a_spell_at_you() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dawn Charm");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    let before = life(&g);
    attack(&mut g, b, 1);
    assert_eq!(life(&g), before, "no combat damage");
    // Mode 2: counter a spell that targets Dawn Charm's controller.
    let mut g = game2();
    let c = hand(&mut g, 1, "Dawn Charm");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(life(&g)[1], 40, "Bolt countered");
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn quest_for_the_goblin_lord_counts_goblins_to_five() {
    let mut g = game2();
    let q = put(&mut g, 0, "Quest for the Goblin Lord");
    let b = put(&mut g, 0, "Grizzly Bears");
    for _ in 0..5 {
        let m = hand(&mut g, 0, "Goblin Motivator");
        cast_with(&mut g, m, yes_or_first);
    }
    assert_eq!(g.obj(q).quest, 5);
    assert_eq!((g.power(b), g.toughness(b)), (4, 2));
}

#[test]
fn swarm_intelligence_copies_an_instant() {
    let mut g = game2();
    put(&mut g, 0, "Swarm Intelligence");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            l[0]
        }
    });
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn beacon_of_unrest_reanimates_from_any_graveyard_and_shuffles_itself() {
    let mut g = game2();
    let ring = graveyard(&mut g, 1, "Sol Ring");
    let b = hand(&mut g, 0, "Beacon of Unrest");
    cast_with(&mut g, b, pick(vec![Target::Object(ring)]));
    let mine = named(&g, 0, "Sol Ring");
    assert_eq!(mine.len(), 1, "under my control");
    assert_eq!(g.obj(b).zone, Zone::Library);
}

#[test]
fn abzan_ascendancy_counters_then_spirits_for_nontoken_deaths() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Abzan Ascendancy");
    cast_with(&mut g, a, first);
    assert_eq!(g.power(b), 3);
    murder(&mut g, b, first);
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 1);
    assert!(g.keywords(s[0]).has(Keywords::FLYING));
}

#[test]
fn stromkirk_occultist_exiles_its_top_card_to_play() {
    let mut g = game2();
    let o = put(&mut g, 0, "Stromkirk Occultist");
    let top = top_cards(&g, 0, 1)[0];
    attack(&mut g, o, 1);
    assert_eq!(g.obj(top).zone, Zone::Exile);
    assert!(g.defs[cid("Stromkirk Occultist")].mana_ext.madness.is_some());
}

#[test]
fn sewer_veillance_cam_taps_on_entering_and_leaving() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sewer-veillance Cam");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            l[0]
        }
    });
    assert!(g.obj(b).tapped, "tapped as it entered");
    let c = named(&g, 0, "Sewer-veillance Cam")[0];
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            l[0]
        }
    });
    assert!(!g.obj(b).tapped, "untapped as it left");
    assert_eq!(g.players[0].hand.len(), before + 2);
}

#[test]
fn slice_and_dice_sweeps_for_four_or_cycles_for_one() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let w = put(&mut g, 0, "Wall of Limbs");
    let s = hand(&mut g, 0, "Slice and Dice");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(b).damage, 1, "cycled: 1 to each creature");
    assert_eq!(g.obj(w).damage, 1);
    let s = hand(&mut g, 0, "Slice and Dice");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn dragon_scarred_bear_regenerates_only_with_total_power_eight() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Dragon-Scarred Bear");
    let regen = Action::Activate(bear, 0);
    assert!(!g.legal_actions().contains(&regen), "total power 3");
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    assert!(
        g.legal_actions().contains(&regen),
        "total power 3 + 2 + 2 + 2 = 9"
    );
    act(&mut g, regen);
    settle(&mut g);
    murder(&mut g, bear, first);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "regenerated");
}
